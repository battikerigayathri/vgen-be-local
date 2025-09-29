use super::vec_impl::{SearchResult, VectorDb, VectorRecord};
use async_trait::async_trait;
use qdrant_client::qdrant::{
    CreateCollectionBuilder, Distance, PointStruct, QueryPointsBuilder, ScalarQuantizationBuilder,
    UpsertPointsBuilder, VectorParamsBuilder,
};
use qdrant_client::{Payload, Qdrant};
use serde_json::json;
use tracing::debug;
use uuid::Uuid;

pub struct QdrantVectorDb {
    client: Qdrant,
}

impl QdrantVectorDb {
    pub fn new() -> Self {
        let qdrant_url = std::env::var("QDRANT_URL").unwrap_or("http://localhost:6334".to_string());
        let client = Qdrant::from_url(&qdrant_url).build().unwrap();
        Self { client }
    }
}

#[async_trait]
impl VectorDb for QdrantVectorDb {
    async fn create_collection(&self, name: &str, vector_size: usize) -> anyhow::Result<()> {
        let collection_name = name.to_string();
        self.client
            .create_collection(
                CreateCollectionBuilder::new(&collection_name)
                    .vectors_config(VectorParamsBuilder::new(
                        vector_size as u64,
                        Distance::Cosine,
                    ))
                    .quantization_config(ScalarQuantizationBuilder::default()),
            )
            .await?;
        let collection_info = self.client.collection_info(collection_name).await?;
        dbg!(collection_info);
        Ok(())
    }

    async fn collection_exists(&self, name: &str) -> anyhow::Result<bool> {
        let collection_name = name.to_string();
        let collection_exists = self
            .client
            .collection_exists(collection_name.clone())
            .await
            .unwrap();
        if collection_exists {
            Ok(true)
        } else {
            debug!("Collection {} does not exist", collection_name);
            Ok(false)
        }
    }

    async fn insert_vector(&self, collection: &str, record: VectorRecord) -> anyhow::Result<()> {
        let collection_name = collection.to_string();
        let payload = Payload::try_from(json!(record.payload)).unwrap();
        let point = PointStruct::new(record.id.to_string(), record.vector, payload);
        self.client
            .upsert_points(UpsertPointsBuilder::new(&collection_name, vec![point]).wait(true))
            .await
            .unwrap();
        Ok(())
    }

    async fn search(
        &self,
        collection: &str,
        query_vector: Vec<f32>,
        top_k: usize,
    ) -> anyhow::Result<Vec<SearchResult>> {
        let collection_name = collection.to_string();
        let search_result = self
            .client
            .query(
                QueryPointsBuilder::new(&collection_name)
                    .query(query_vector)
                    .limit(top_k as u64),
            )
            .await
            .unwrap();
        let records: Vec<SearchResult> = search_result
            .result
            .into_iter()
            .filter_map(|point| {
                point.id.and_then(|point_id| {
                    match point_id.point_id_options {
                        Some(qdrant_client::qdrant::point_id::PointIdOptions::Uuid(uuid_str)) => {
                            Uuid::parse_str(&uuid_str).ok().map(|uuid| SearchResult {
                                id: uuid,
                                score: point.score,
                                payload: Some(
                                    serde_json::to_value(point.payload)
                                        .unwrap_or_else(|_| json!({})),
                                ),
                            })
                        }
                        Some(qdrant_client::qdrant::point_id::PointIdOptions::Num(_)) => {
                            // Handle numerical IDs if needed, otherwise skip
                            None
                        }
                        None => None,
                    }
                })
            })
            .collect();
        Ok(records)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::runtime::Runtime;

    #[test]
    fn test_create_collection() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let qdrant_db = QdrantVectorDb::new();
            let result = qdrant_db.create_collection("test_collection", 3).await;
            assert!(result.is_ok());
        });
    }

    #[test]
    fn test_collection_exists() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let qdrant_db = QdrantVectorDb::new();
            let result = qdrant_db.collection_exists("test_collection").await;
            assert!(result.is_ok());
        });
    }
    #[test]
    fn test_insert_vector() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let qdrant_db = QdrantVectorDb::new();
            let record = VectorRecord {
                id: Uuid::new_v4(),
                vector: vec![0.1, 0.2, 0.3],
                payload: Some(json!({
                    "color": "blue",
                    "value": 42
                })),
            };
            let result = qdrant_db.insert_vector("test_collection", record).await;
            assert!(result.is_ok());
        });
    }
    #[test]
    fn test_search() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let qdrant_db = QdrantVectorDb::new();
            let result = qdrant_db
                .search("test_collection", vec![0.1, 0.2, 0.3], 5)
                .await;
            println!("Search result: {:?}", result);
            assert!(result.is_ok());
        });
    }
}
