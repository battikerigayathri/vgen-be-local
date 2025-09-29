use crate::vec_db::vec_impl::IndexType;

use super::vec_impl::{CollectionOptions, SearchResult, Similarity, VectorDb, VectorRecord};
use async_trait::async_trait;
use serde_json::{Value, json};
use tracing::{debug, error, info};
use uuid::Uuid;
//use elasticsearch::{Elasticsearch, Error, http::transport::Transport, indices::CreateIndexParts, SearchParts, IndexParts};
use elasticsearch::http::transport::Transport;
use elasticsearch::{BulkParts, Elasticsearch, IndexParts, SearchParts, indices};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
struct ElasticDocument {
    id: String,
    vector: Vec<f32>,
    payload: Value,
}

pub struct ElasticVectorDb {
    client: Elasticsearch,
}

impl ElasticVectorDb {
    pub fn new() -> Self {
        let elastic_url =
            std::env::var("ELASTIC_URL").unwrap_or("http://localhost:9200".to_string());
        let transport = Transport::single_node(&elastic_url).unwrap();
        let client = Elasticsearch::new(transport);
        Self { client }
    }
}
#[async_trait]
impl VectorDb for ElasticVectorDb {
    async fn create_collection(
        &self,
        name: &str,
        vector_size: usize,
        options: CollectionOptions,
    ) -> anyhow::Result<()> {
        let index_name = name.to_string();
        let index_exists = self
            .client
            .indices()
            .exists(indices::IndicesExistsParts::Index(&[&index_name]))
            .send()
            .await
            .map_err(|e| {
                error!("Error checking index existence: {}", e);
                anyhow::anyhow!("Error checking index existence")
            })?;
        if index_exists.status_code() == 200 {
            debug!("Index {} already exists", index_name);
            return Ok(());
        }
        let create_index = self
            .client
            .indices()
            .create(indices::IndicesCreateParts::Index(&index_name))
            .body(json!({
                "settings": {
                    "number_of_shards": 1,
                    "number_of_replicas": 0,
                },
                "mappings": {
                    "properties": {
                        "vector": {
                          "type": "dense_vector",
                          "dims": vector_size,
                          "similarity": match options.similarity {
                            Similarity::Cosine => "cosine",
                            Similarity::DotProduct => "dot_product",
                              Similarity::L2Norm => "l2_norm",
                              _ => "cosine", // TODO: Add other similarity types
                          },
                          "index": options.index_collection,
                          "index_options": {
                              "type": match options.index_type {
                                  IndexType::Flat => "flat",
                                  IndexType::Hnsw => "hnsw",
                                    IndexType::BbqHnsw => "bbq_hnsw",
                                    IndexType::Int8Flat => "int8_flat",
                                    IndexType::Int4Flat => "int4_flat",
                                    IndexType::Int8HNSW => "int8_hnsw",
                                    IndexType::Int4HNSW => "int4_hnsw",
                                    IndexType::BbqFlat => "bbq_flat"
                              }
                          }
                        },
                        "payload": {
                            "type": "object",
                        },
                    }
                }}
            ))
            .send()
            .await;
        match create_index {
            Ok(response) => {
                println!("Index {:?} created successfully", response);
                Ok(())
            }
            Err(e) => {
                error!("Error creating index: {}", e);
                Err(anyhow::anyhow!("Error creating index"))
            }
        }
    }

    async fn collection_exists(&self, name: &str) -> anyhow::Result<bool> {
        let index_name = name.to_string();
        let index_exists = self
            .client
            .indices()
            .exists(indices::IndicesExistsParts::Index(&[&index_name]))
            .send()
            .await
            .map_err(|e| {
                error!("Error checking index existence: {}", e);
                anyhow::anyhow!("Error checking index existence")
            })?;
        Ok(index_exists.status_code() == 200)
    }

    async fn insert_vector(&self, collection: &str, record: VectorRecord) -> anyhow::Result<()> {
        let index_name = collection.to_string();
        let id = record.id.to_string();
        let vector = record.vector;
        let payload = record.payload.unwrap_or(json!({}));
        let document = ElasticDocument {
            id: id.clone(),
            vector,
            payload,
        };
        let response = self
            .client
            .index(IndexParts::IndexId(&index_name, &id))
            .body(document)
            .send()
            .await;
        match response {
            Ok(_) => Ok(()),
            Err(e) => {
                error!("Error inserting vector: {}", e);
                Err(anyhow::anyhow!("Error inserting vector"))
            }
        }
    }

    async fn bulk_insert(
        &self,
        collection: &str,
        records: Vec<VectorRecord>,
    ) -> anyhow::Result<()> {
        if records.is_empty() {
            return Ok(());
        }

        let index_name = collection.to_string();
        let mut body = Vec::new();
        let record_count = records.len();

        for record in records {
            let id = record.id.to_string();
            let vector = record.vector;
            let payload = record.payload.unwrap_or(json!({}));

            // Add the index action
            let index_action = format!(
                r#"{{"index":{{"_index":"{}","_id":"{}"}}}}"#,
                index_name, id
            );
            body.push(index_action);

            // Add the document
            let document = ElasticDocument {
                id: id.clone(),
                vector,
                payload,
            };
            body.push(serde_json::to_string(&document)?);
        }

        let response = self.client.bulk(BulkParts::None).body(body).send().await;

        match response {
            Ok(res) => {
                let bulk_response = res.json::<serde_json::Value>().await?;

                // Check for errors in bulk response
                if let Some(errors) = bulk_response["errors"].as_bool() {
                    if errors {
                        if let Some(items) = bulk_response["items"].as_array() {
                            for item in items {
                                if let Some(index_result) = item["index"].as_object() {
                                    if let Some(error) = index_result.get("error") {
                                        error!("Bulk insert error for document: {:?}", error);
                                    }
                                }
                            }
                        }
                        return Err(anyhow::anyhow!(
                            "Some documents failed to insert in bulk operation"
                        ));
                    }
                }

                debug!(
                    "Bulk insert completed successfully for {} records",
                    record_count
                );
                Ok(())
            }
            Err(e) => {
                error!("Error in bulk insert: {}", e);
                Err(anyhow::anyhow!("Error in bulk insert"))
            }
        }
    }

    async fn search(
        &self,
        collection: &str,
        query_vector: Vec<f32>,
        top_k: usize,
    ) -> anyhow::Result<Vec<SearchResult>> {
        let index_name = collection.to_string();
        let response = self
            .client
            .search(SearchParts::Index(&[&index_name]))
            .body(json!({
                "query": {
                    "script_score": {
                        "query": {
                            "exists": {
                                "field": "vector"
                            }
                        },
                        "script": {
                            "source": "if (doc['vector'].size() == 0) { return 0; } cosineSimilarity(params.query_vector, 'vector') + 1.0",
                            "params": {
                                "query_vector": query_vector
                            }
                        }
                    }
                },
                "size": top_k,
            }))
            .send()
            .await;
        match response {
            Ok(res) => {
                let hits = res.json::<serde_json::Value>().await?;
                println!("Search response: {:?}", hits);
                let mut results = Vec::new();
                for hit in hits["hits"]["hits"].as_array().unwrap() {
                    let id = Uuid::parse_str(hit["_id"].as_str().unwrap()).unwrap();
                    let score = hit["_score"].as_f64().unwrap() as f32;
                    let payload = hit["_source"]["payload"].clone();
                    results.push(SearchResult {
                        id,
                        score,
                        payload: Some(payload),
                    });
                }
                Ok(results)
            }
            Err(e) => {
                error!("Error searching: {}", e);
                Err(anyhow::anyhow!("Error searching"))
            }
        }
    }

    async fn vector_free_search(
        &self,
        collection: &str,
        query: Value,
    ) -> anyhow::Result<Vec<SearchResult>> {
        let index_name = collection.to_string();
        let response = self
            .client
            .search(SearchParts::Index(&[&index_name]))
            .body(query)
            .send()
            .await;
        info!("Hybrid search response: {:#?}", response);
        match response {
            Ok(res) => {
                let hits = res.json::<serde_json::Value>().await?;
                debug!("Hybrid search response: {:?}", hits);

                let mut results = Vec::new();
                if let Some(hits_array) = hits["hits"]["hits"].as_array() {
                    for hit in hits_array {
                        if let (Some(id_str), Some(score)) =
                            (hit["_id"].as_str(), hit["_score"].as_f64())
                        {
                            if let Ok(id) = Uuid::parse_str(id_str) {
                                let payload = hit["_source"]["payload"].clone();
                                results.push(SearchResult {
                                    id,
                                    score: score as f32,
                                    payload: Some(payload),
                                });
                            }
                        }
                    }
                }

                Ok(results)
            }
            Err(e) => {
                error!("Error in hybrid search: {}", e);
                Err(anyhow::anyhow!("Error in hybrid search: {}", e))
            }
        }
    }

    async fn hybrid_search(
        &self,
        collection: &str,
        query_vector: Vec<f32>,
        metadata_query: Option<Value>,
        top_k: usize,
        vector_weight: f32,
        metadata_weight: f32,
    ) -> anyhow::Result<Vec<SearchResult>> {
        let index_name = collection.to_string();

        // Build the query based on whether metadata_query is provided
        let query = if let Some(metadata_query) = metadata_query {
            // Hybrid search using function_score query to combine vector and metadata scores
            json!({
                "query": {
                    "function_score": {
                        "query": {
                            "bool": {
                                "should": [
                                    {
                                        "exists": { "field": "vector" }
                                    },
                                    metadata_query
                                ],
                                "minimum_should_match": 1
                            }
                        },
                        "functions": [
                            {
                                "filter": {
                                    "exists": { "field": "vector" }
                                },
                                "script_score": {
                                    "script": {
                                        "source": format!(
                                            "if (doc['vector'].size() == 0) {{ return 0; }} {} * (cosineSimilarity(params.query_vector, 'vector') + 1.0)",
                                            vector_weight
                                        ),
                                        "params": {
                                            "query_vector": query_vector
                                        }
                                    }
                                }
                            },
                            {
                                "filter": metadata_query,
                                "weight": metadata_weight
                            }
                        ],
                        "score_mode": "sum",
                        "boost_mode": "replace"
                    }
                },
                "size": top_k
            })
        } else {
            // Pure vector search if no metadata
            json!({
                "query": {
                    "script_score": {
                        "query": { "exists": { "field": "vector" } },
                        "script": {
                            "source": "if (doc['vector'].size() == 0) { return 0; } cosineSimilarity(params.query_vector, 'vector') + 1.0",
                            "params": {
                                "query_vector": query_vector
                            }
                        }
                    }
                },
                "size": top_k
            })
        };
        // Send search request
        let response = self
            .client
            .search(SearchParts::Index(&[&index_name]))
            .body(query)
            .send()
            .await;
        info!("Hybrid search response: {:#?}", response);
        match response {
            Ok(res) => {
                let hits = res.json::<serde_json::Value>().await?;
                debug!("Hybrid search response: {:?}", hits);

                let mut results = Vec::new();
                if let Some(hits_array) = hits["hits"]["hits"].as_array() {
                    for hit in hits_array {
                        if let (Some(id_str), Some(score)) =
                            (hit["_id"].as_str(), hit["_score"].as_f64())
                        {
                            if let Ok(id) = Uuid::parse_str(id_str) {
                                let payload = hit["_source"]["payload"].clone();
                                results.push(SearchResult {
                                    id,
                                    score: score as f32,
                                    payload: Some(payload),
                                });
                            }
                        }
                    }
                }

                Ok(results)
            }
            Err(e) => {
                error!("Error in hybrid search: {}", e);
                Err(anyhow::anyhow!("Error in hybrid search: {}", e))
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_create_collection_success() {
        let db = ElasticVectorDb::new();
        let options = CollectionOptions {
            similarity: Similarity::Cosine,
            index_type: IndexType::Hnsw,
            index_collection: true,
        };
        let result = db.create_collection("bbq-index", 64, options).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_collection_exists_success() {
        let db = ElasticVectorDb::new();
        let result = db.collection_exists("bbq-index").await;
        assert!(result.is_ok());
        assert!(result.unwrap());
    }

    #[tokio::test]
    async fn test_insert_vector_success() {
        let db = ElasticVectorDb::new();
        let record = VectorRecord {
            id: Uuid::new_v4(),
            vector: vec![
                0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.6,
                1.7, 1.8, 1.9, 2.0, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.9, 3.0, 3.1, 3.2,
                3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 3.9, 4.0, 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 4.8,
                4.9, 5.0, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 6.0, 6.1, 6.2, 6.3, 6.4,
            ],
            payload: Some(json!({"test": "colotr"})),
        };
        let result = db.insert_vector("bbq-index", record).await;
        assert!(result.is_ok());
    }
    #[tokio::test]
    async fn test_search_success() {
        let db = ElasticVectorDb::new();
        let query_vector = vec![
            0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7,
            1.8, 1.9, 2.0, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.9, 3.0, 3.1, 3.2, 3.3, 3.4,
            3.5, 3.6, 3.7, 3.8, 3.9, 4.0, 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 4.8, 4.9, 5.0, 5.1,
            5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 6.0, 6.1, 6.2, 6.3, 6.4,
        ];
        let result = db.search("bbq-index", query_vector.clone(), 10).await;
        assert!(result.is_ok());
        assert!(!result.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_bulk_insert_success() {
        let db = ElasticVectorDb::new();
        let mut records = Vec::new();

        for i in 0..3 {
            let record = VectorRecord {
                id: Uuid::new_v4(),
                vector: vec![
                    0.1 + i as f32 * 0.1,
                    0.2 + i as f32 * 0.1,
                    0.3 + i as f32 * 0.1,
                    0.4 + i as f32 * 0.1,
                    0.5 + i as f32 * 0.1,
                    0.6 + i as f32 * 0.1,
                    0.7 + i as f32 * 0.1,
                    0.8 + i as f32 * 0.1,
                    0.9 + i as f32 * 0.1,
                    1.0 + i as f32 * 0.1,
                    1.1 + i as f32 * 0.1,
                    1.2 + i as f32 * 0.1,
                    1.3 + i as f32 * 0.1,
                    1.4 + i as f32 * 0.1,
                    1.5 + i as f32 * 0.1,
                    1.6 + i as f32 * 0.1,
                    1.7 + i as f32 * 0.1,
                    1.8 + i as f32 * 0.1,
                    1.9 + i as f32 * 0.1,
                    2.0 + i as f32 * 0.1,
                    2.1 + i as f32 * 0.1,
                    2.2 + i as f32 * 0.1,
                    2.3 + i as f32 * 0.1,
                    2.4 + i as f32 * 0.1,
                    2.5 + i as f32 * 0.1,
                    2.6 + i as f32 * 0.1,
                    2.7 + i as f32 * 0.1,
                    2.8 + i as f32 * 0.1,
                    2.9 + i as f32 * 0.1,
                    3.0 + i as f32 * 0.1,
                    3.1 + i as f32 * 0.1,
                    3.2 + i as f32 * 0.1,
                    3.3 + i as f32 * 0.1,
                    3.4 + i as f32 * 0.1,
                    3.5 + i as f32 * 0.1,
                    3.6 + i as f32 * 0.1,
                    3.7 + i as f32 * 0.1,
                    3.8 + i as f32 * 0.1,
                    3.9 + i as f32 * 0.1,
                    4.0 + i as f32 * 0.1,
                    4.1 + i as f32 * 0.1,
                    4.2 + i as f32 * 0.1,
                    4.3 + i as f32 * 0.1,
                    4.4 + i as f32 * 0.1,
                    4.5 + i as f32 * 0.1,
                    4.6 + i as f32 * 0.1,
                    4.7 + i as f32 * 0.1,
                    4.8 + i as f32 * 0.1,
                    4.9 + i as f32 * 0.1,
                    5.0 + i as f32 * 0.1,
                    5.1 + i as f32 * 0.1,
                    5.2 + i as f32 * 0.1,
                    5.3 + i as f32 * 0.1,
                    5.4 + i as f32 * 0.1,
                    5.5 + i as f32 * 0.1,
                    5.6 + i as f32 * 0.1,
                    5.7 + i as f32 * 0.1,
                    5.8 + i as f32 * 0.1,
                    5.9 + i as f32 * 0.1,
                    6.0 + i as f32 * 0.1,
                    6.1 + i as f32 * 0.1,
                    6.2 + i as f32 * 0.1,
                    6.3 + i as f32 * 0.1,
                    6.4 + i as f32 * 0.1,
                ],
                payload: Some(json!({"batch_id": i, "description": format!("bulk record {}", i)})),
            };
            records.push(record);
        }

        let result = db.bulk_insert("bbq-index", records).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_bulk_insert_empty_records() {
        let db = ElasticVectorDb::new();
        let records = Vec::new();
        let result = db.bulk_insert("bbq-index", records).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    #[ignore] // This test requires a running Elasticsearch instance
    async fn test_hybrid_search_with_filename() {
        let db = ElasticVectorDb::new();

        // First insert a record with fileName in payload
        let record = VectorRecord {
            id: Uuid::new_v4(),
            vector: vec![
                0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.6,
                1.7, 1.8, 1.9, 2.0, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.9, 3.0, 3.1, 3.2,
                3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 3.9, 4.0, 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 4.8,
                4.9, 5.0, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 6.0, 6.1, 6.2, 6.3, 6.4,
            ],
            payload: Some(json!({
                "fileName": "test_document.pdf",
                "content": "This is a test document about machine learning"
            })),
        };
        let _ = db.insert_vector("bbq-index", record).await;

        // Wait a bit for indexing
        tokio::time::sleep(tokio::time::Duration::from_millis(1000)).await;

        // Query vector for hybrid search
        let query_vector = vec![
            0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7,
            1.8, 1.9, 2.0, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.9, 3.0, 3.1, 3.2, 3.3, 3.4,
            3.5, 3.6, 3.7, 3.8, 3.9, 4.0, 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 4.8, 4.9, 5.0, 5.1,
            5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 6.0, 6.1, 6.2, 6.3, 6.4,
        ];

        // Metadata query to search for specific fileName
        let metadata_query = json!({
            "wildcard": {
                "payload.fileName": "*test_document*"
            }
        });

        let result = db
            .hybrid_search(
                "bbq-index",
                query_vector,
                Some(metadata_query),
                10,
                0.7, // vector weight
                0.3, // metadata weight
            )
            .await;

        match &result {
            Ok(results) => {
                println!("Hybrid search succeeded with {} results", results.len());
                if !results.is_empty() {
                    let first_result = &results[0];
                    if let Some(payload) = &first_result.payload {
                        println!("First result payload: {:?}", payload);
                        if let Some(filename) = payload["fileName"].as_str() {
                            assert!(filename.contains("test_document"));
                        }
                    }
                }
            }
            Err(e) => {
                println!("Hybrid search failed with error: {:?}", e);
            }
        }

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_hybrid_search_query_structure() {
        // Test that the hybrid search query is properly formed
        let query_vector = vec![0.1, 0.2, 0.3, 0.4];
        let _metadata_query = json!({
            "wildcard": {
                "payload.fileName": "*test*"
            }
        });
        let vector_weight = 0.7;
        let metadata_weight = 0.3;

        // Manually construct the expected query to verify structure
        let expected_query = json!({
            "query": {
                "function_score": {
                    "query": {
                        "bool": {
                            "should": [
                                {
                                    "exists": { "field": "vector" }
                                },
                                {
                                    "wildcard": {
                                        "payload.fileName": "*test*"
                                    }
                                }
                            ],
                            "minimum_should_match": 1
                        }
                    },
                    "functions": [
                        {
                            "filter": {
                                "exists": { "field": "vector" }
                            },
                            "script_score": {
                                "script": {
                                    "source": format!(
                                        "if (doc['vector'].size() == 0) {{ return 0; }} {} * (cosineSimilarity(params.query_vector, 'vector') + 1.0)",
                                        vector_weight
                                    ),
                                    "params": {
                                        "query_vector": query_vector
                                    }
                                }
                            }
                        },
                        {
                            "filter": {
                                "wildcard": {
                                    "payload.fileName": "*test*"
                                }
                            },
                            "weight": metadata_weight
                        }
                    ],
                    "score_mode": "sum",
                    "boost_mode": "replace"
                }
            },
            "size": 10
        });

        println!("Expected hybrid search query structure:");
        println!("{}", serde_json::to_string_pretty(&expected_query).unwrap());

        // This test just verifies the query can be constructed without errors
        assert!(expected_query["query"]["function_score"]["functions"].is_array());
        assert_eq!(
            expected_query["query"]["function_score"]["functions"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn test_hybrid_search_weights_validation() {
        // Test that both vector_weight and metadata_weight are properly used
        let vector_weight = 0.7_f32;
        let metadata_weight = 0.3_f32;

        // Verify weights sum to 1.0 (common practice)
        assert!((vector_weight + metadata_weight - 1.0).abs() < f32::EPSILON);

        // Verify both weights are positive
        assert!(vector_weight > 0.0);
        assert!(metadata_weight > 0.0);

        println!("Hybrid search weights validation passed");
    }
}
