use async_trait::async_trait;
use futures::stream::TryStreamExt;
use mongodb::{
    Client, Collection, Database,
    bson::{self, Bson, Document, doc, oid::ObjectId},
    options::ClientOptions,
};
use serde_json::Value;
use tracing::{error, info};

use crate::db::db_impl::{CollectionManager, DocumentManager, QueryOptions};

#[derive(Debug, Clone)]
pub struct MongoDB {
    client: Client,
    db_name: String,
}

impl MongoDB {
    pub async fn new() -> Self {
        let mongo_url =
            std::env::var("MONGO_URL").unwrap_or_else(|_| "mongodb://localhost:27017".to_string());
        let db_name = std::env::var("DB_NAME").unwrap_or_else(|_| "resmed_ai".to_string());
        let client_options = ClientOptions::parse(mongo_url).await.unwrap();
        let client = Client::with_options(client_options).unwrap();
        MongoDB {
            client,
            db_name: db_name.to_string(),
        }
    }

    fn database(&self) -> Database {
        self.client.database(&self.db_name)
    }

    fn collection(&self, name: &str) -> Collection<Document> {
        self.database().collection::<Document>(name)
    }

    fn value_to_document(&self, value: Value) -> anyhow::Result<Document> {
        match value {
            Value::Object(map) => {
                let mut doc = Document::new();
                for (key, val) in map {
                    doc.insert(key, Self::convert_value(val)?);
                }
                Ok(doc)
            }
            _ => Err(anyhow::anyhow!("Expected an object for query")),
        }
    }

    fn convert_value(val: Value) -> anyhow::Result<bson::Bson> {
        match val {
            Value::Object(obj) => {
                // Handle special MongoDB Extended JSON formats
                if obj.len() == 1 {
                    // Handle { "$date": "2023-01-01T00:00:00Z" }
                    if let Some(date_str) = obj.get("$date").and_then(|v| v.as_str()) {
                        if let Ok(datetime) = chrono::DateTime::parse_from_rfc3339(date_str) {
                            return Ok(bson::Bson::DateTime(bson::DateTime::from_chrono(
                                datetime.with_timezone(&chrono::Utc),
                            )));
                        }
                    }
                    // Handle { "$oid": "507f1f77bcf86cd799439011" }
                    if let Some(oid_str) = obj.get("$oid").and_then(|v| v.as_str()) {
                        return Ok(bson::Bson::ObjectId(ObjectId::parse_str(oid_str)?));
                    }
                }

                // Handle regular objects - convert recursively
                let mut sub_doc = Document::new();
                for (k, v) in obj {
                    let converted_value = Self::convert_value(v)?;

                    // If the converted value is a DateTime or ObjectId from $date/$oid,
                    // insert it directly without the wrapper object
                    sub_doc.insert(k, converted_value);
                }
                Ok(bson::Bson::Document(sub_doc))
            }
            Value::String(s) => {
                // Only check for ObjectId if length is 24, no automatic date parsing
                if s.len() == 24 && ObjectId::parse_str(&s).is_ok() {
                    Ok(bson::Bson::ObjectId(ObjectId::parse_str(&s)?))
                } else {
                    Ok(bson::Bson::String(s))
                }
            }
            Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    Ok(bson::Bson::Int64(i))
                } else if let Some(f) = n.as_f64() {
                    Ok(bson::Bson::Double(f))
                } else {
                    Err(anyhow::anyhow!("Unsupported number type"))
                }
            }
            Value::Bool(b) => Ok(bson::Bson::Boolean(b)),
            Value::Array(arr) => {
                let vals = arr
                    .into_iter()
                    .map(Self::convert_value)
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(bson::Bson::Array(vals))
            }
            Value::Null => Ok(bson::Bson::Null),
        }
    }
}

#[async_trait]
impl CollectionManager for MongoDB {
    async fn create_collection(&self, name: &str) -> anyhow::Result<()> {
        let db = self.database();
        db.create_collection(name).await?;
        info!("Collection {} created successfully", name);
        Ok(())
    }

    async fn delete_collection(&self, name: &str) -> anyhow::Result<()> {
        let db: Database = self.database();
        let collection = db.collection::<Document>(name);
        let result = collection.drop().await;
        match result {
            Ok(_) => {
                info!("Collection {} deleted successfully", name);
                Ok(())
            }
            Err(e) => {
                error!("Failed to delete collection {}: {}", name, e);
                Err(anyhow::anyhow!("Failed to delete collection"))
            }
        }
    }

    async fn collection_exists(&self, name: &str) -> anyhow::Result<bool> {
        let db = self.database();
        let collection_names = db.list_collection_names().await?;
        Ok(collection_names.contains(&name.to_string()))
    }

    async fn list_collections(&self) -> anyhow::Result<Vec<String>> {
        let db = self.database();
        let collection_names = db.list_collection_names().await?;
        Ok(collection_names)
    }
}

#[async_trait]
impl DocumentManager for MongoDB {
    async fn insert_document(&self, collection: &str, document: Value) -> anyhow::Result<Value> {
        let collection = self.collection(collection);
        let doc = self.value_to_document(document)?;
        let result = collection.insert_one(doc).await?;
        info!("Insert result: {:?}", result);
        let id = match result.inserted_id.as_object_id() {
            Some(object_id) => object_id,
            None => return Err(anyhow::anyhow!("Failed to get inserted ID")),
        };
        info!("Document inserted successfully with ID: {}", id);

        let record = self.get_document(collection.name(), id).await?;
        Ok(serde_json::to_value(record)?)
    }

    async fn get_document(&self, collection: &str, id: ObjectId) -> anyhow::Result<Option<Value>> {
        let collection = self.collection(collection);
        let filter = doc! {"_id": id};
        let result = collection.find_one(filter).await?;
        match result {
            Some(document) => {
                let bson = Bson::Document(document);
                let value = mongodb::bson::from_bson(bson)?;
                Ok(Some(value))
            }
            None => Ok(None),
        }
    }

    async fn update_document(
        &self,
        collection: &str,
        id: ObjectId,
        document: Value,
    ) -> anyhow::Result<()> {
        let collection = self.collection(collection);
        let filter = doc! {"_id": id};
        let update = doc! {"$set": self.value_to_document(document)?};

        let result = collection.update_one(filter, update).await?;
        if result.modified_count == 0 {
            error!("Document with ID {} not found", id);
            return Err(anyhow::anyhow!("Document not found"));
        }

        info!("Document with ID {} updated successfully", id);
        Ok(())
    }

    async fn delete_document(&self, collection: &str, id: ObjectId) -> anyhow::Result<()> {
        let collection = self.collection(collection);
        let filter = doc! {"_id": id};
        let result = collection.delete_one(filter).await?;

        if result.deleted_count == 0 {
            error!("Document with ID {} not found", id);
            return Err(anyhow::anyhow!("Document not found"));
        }

        info!("Document with ID {} deleted successfully", id);
        Ok(())
    }

    async fn query_documents(
        &self,
        collection: &str,
        query: Value,
        options: Option<QueryOptions>,
    ) -> anyhow::Result<Vec<Value>> {
        let collection = self.collection(collection);
        let filter = self.value_to_document(query)?;

        // Build the find options
        let mut find_options = mongodb::options::FindOptions::default();

        if let Some(opts) = &options {
            // Handle sorting
            if let Some(sort_by) = &opts.sort_by {
                let mut sort_doc = mongodb::bson::Document::new();
                for (field, order) in sort_by {
                    let sort_value = match order {
                        crate::db::db_impl::SortOrderEnum::ASC => 1,
                        crate::db::db_impl::SortOrderEnum::DESC => -1,
                    };
                    sort_doc.insert(field, sort_value);
                }
                find_options.sort = Some(sort_doc);
            }

            // Handle limit
            if let Some(limit) = opts.limit {
                find_options.limit = Some(limit as i64);
            }

            // Handle skip
            if let Some(skip) = opts.skip {
                find_options.skip = Some(skip);
            }
        }

        let mut cursor = collection.find(filter).with_options(find_options).await?;

        let mut results = Vec::new();

        while let Some(mut doc) = cursor.try_next().await? {
            if let Some(opts) = &options {
                doc = self.populate_document(doc, opts).await?;
            }

            results.push(mongodb::bson::from_bson(Bson::Document(doc))?);
        }

        Ok(results)
    }
}

impl MongoDB {
    /// Recursively populates document fields based on the provided QueryOptions.
    ///
    /// This method performs deep population of related documents by:
    /// 1. Finding ObjectId references in the specified paths
    /// 2. Fetching related documents from the specified collections
    /// 3. Recursively populating nested fields if options are provided
    /// 4. Replacing ObjectId references with full document objects
    ///
    /// # Arguments
    /// * `doc` - The document to populate
    /// * `options` - The query options containing populate specifications
    ///
    /// # Returns
    /// A Future that resolves to the populated document
    ///
    /// # Example
    /// ```
    /// // This will populate the 'author' field and recursively populate
    /// // the 'author' field within any populated 'post' documents
    /// let options = QueryOptions {
    ///     populate: Some(vec![
    ///         PopulateOptions {
    ///             path: "author".to_string(),
    ///             from: "users".to_string(),
    ///             options: None,
    ///         },
    ///         PopulateOptions {
    ///             path: "post".to_string(),
    ///             from: "posts".to_string(),
    ///             options: Some(Box::new(QueryOptions {
    ///                 populate: Some(vec![
    ///                     PopulateOptions {
    ///                         path: "author".to_string(),
    ///                         from: "users".to_string(),
    ///                         options: None,
    ///                     }
    ///                 ]),
    ///             })),
    ///         },
    ///     ]),
    /// };
    /// ```
    fn populate_document<'a>(
        &'a self,
        mut doc: Document,
        options: &'a QueryOptions,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<Document>> + Send + 'a>>
    {
        Box::pin(async move {
            if let Some(populate_list) = &options.populate {
                for populate in populate_list {
                    let path = &populate.path;
                    let from = &populate.from;

                    if let Some(field_value) = doc.get(path) {
                        let (ids, is_array) = match field_value {
                            Bson::ObjectId(oid) => (vec![oid.clone()], false),
                            Bson::Array(arr) => {
                                let ids = arr
                                    .iter()
                                    .filter_map(|b| match b {
                                        Bson::ObjectId(oid) => Some(oid.clone()),
                                        _ => None,
                                    })
                                    .collect::<Vec<_>>();
                                (ids, true)
                            }
                            _ => continue,
                        };

                        let related_collection = self.collection(from);
                        let related_cursor = related_collection
                            .find(doc! { "_id": { "$in": &ids } })
                            .await?;

                        let mut related_docs: Vec<Document> =
                            related_cursor.try_collect::<Vec<_>>().await?;

                        // Recursively populate nested documents if options are provided
                        if let Some(nested_options) = &populate.options {
                            for related_doc in &mut related_docs {
                                let populated_doc = self
                                    .populate_document(related_doc.clone(), nested_options)
                                    .await?;
                                *related_doc = populated_doc;
                            }
                        }

                        let related_bson_docs: Vec<Bson> =
                            related_docs.into_iter().map(Bson::Document).collect();

                        doc.insert(
                            path,
                            if is_array {
                                Bson::Array(related_bson_docs)
                            } else {
                                related_bson_docs.get(0).cloned().unwrap_or(Bson::Null)
                            },
                        );
                    }
                }
            }

            Ok(doc)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::db_impl::{PopulateOptions, QueryOptions};
    use serde_json::json;

    #[tokio::test]
    async fn test_recursive_populate() {
        // Initialize the tracing subscriber for tests
        tracing_subscriber::fmt().init();
        let mongo_db = MongoDB::new().await;

        // Create test collections
        let users_collection = "test_users";
        let posts_collection = "test_posts";
        let comments_collection = "test_comments";

        mongo_db.create_collection(users_collection).await.unwrap();
        mongo_db.create_collection(posts_collection).await.unwrap();
        mongo_db
            .create_collection(comments_collection)
            .await
            .unwrap();

        // Insert a user
        let user_doc = json!({
            "name": "John Doe",
            "email": "john@example.com"
        });
        let user_result = mongo_db
            .insert_document(users_collection, user_doc)
            .await
            .unwrap();
        let user_id = user_result["_id"]["$oid"].as_str().unwrap();

        // Insert a post
        let post_doc = json!({
            "title": "My First Post",
            "content": "This is the content of my first post",
            "author": user_id
        });
        let post_result = mongo_db
            .insert_document(posts_collection, post_doc)
            .await
            .unwrap();
        let post_id = post_result["_id"]["$oid"].as_str().unwrap();

        // Insert a comment
        let comment_doc = json!({
            "text": "Great post!",
            "author": user_id,
            "post": post_id
        });
        let _comment_result = mongo_db
            .insert_document(comments_collection, comment_doc)
            .await
            .unwrap();

        // Test recursive population
        let query = json!({});
        let populate_options = QueryOptions {
            populate: Some(vec![
                PopulateOptions {
                    path: "author".to_string(),
                    from: users_collection.to_string(),
                    options: None,
                },
                PopulateOptions {
                    path: "post".to_string(),
                    from: posts_collection.to_string(),
                    options: Some(Box::new(QueryOptions {
                        populate: Some(vec![PopulateOptions {
                            path: "author".to_string(),
                            from: users_collection.to_string(),
                            options: None,
                        }]),
                        sort_by: None,
                        limit: None,
                        skip: None,
                    })),
                },
            ]),
            sort_by: None,
            limit: None,
            skip: None,
        };

        let results = mongo_db
            .query_documents(comments_collection, query, Some(populate_options))
            .await
            .unwrap();

        assert_eq!(results.len(), 1);
        let comment = &results[0];

        // Check that author is populated
        assert!(comment["author"].is_object());
        assert_eq!(comment["author"]["name"], "John Doe");
        assert_eq!(comment["author"]["email"], "john@example.com");

        // Check that post is populated
        assert!(comment["post"].is_object());
        assert_eq!(comment["post"]["title"], "My First Post");
        assert_eq!(
            comment["post"]["content"],
            "This is the content of my first post"
        );

        // Check that post's author is also populated (recursive)
        assert!(comment["post"]["author"].is_object());
        assert_eq!(comment["post"]["author"]["name"], "John Doe");
        assert_eq!(comment["post"]["author"]["email"], "john@example.com");

        // Verify the comment's own fields
        assert_eq!(comment["text"], "Great post!");

        // Print the result for debugging
        info!(
            "Recursive population result: {}",
            serde_json::to_string_pretty(&comment).unwrap()
        );

        // Clean up
        mongo_db.delete_collection(users_collection).await.unwrap();
        mongo_db.delete_collection(posts_collection).await.unwrap();
        mongo_db
            .delete_collection(comments_collection)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_mongo_db() {
        let mongo_db = MongoDB::new().await;

        // Test creating a collection
        let collection_name = "test_collection";
        mongo_db.create_collection(collection_name).await.unwrap();

        // Test inserting a document
        let document = json!({
            "name": "Alice",
            "age": 30,
            "city": "New York"
        });
        let binding = mongo_db
            .insert_document(collection_name, document)
            .await
            .unwrap();
        let id = binding
            .as_object()
            .and_then(|obj| obj.get("_id"))
            .and_then(|id| id.as_object())
            .and_then(|obj| obj.get("$oid"))
            .and_then(|oid| oid.as_str())
            .unwrap_or("");
        let record_id = mongodb::bson::oid::ObjectId::parse_str(id.to_string()).unwrap();
        assert!(!record_id.to_string().is_empty());
        // Test getting a document
        let retrieved_doc = mongo_db
            .get_document(collection_name, record_id)
            .await
            .unwrap();
        let query = json!({
            "_id": id
        });
        let query_doc = mongo_db
            .query_documents(collection_name, query, None)
            .await
            .unwrap();
        let json_value: Value = serde_json::to_value(query_doc).unwrap();
        info!("Retrieved document as JSON: {}", json_value);
        assert!(retrieved_doc.is_some());

        // Test updating a document
        let updated_document = json!({
            "name": "Alice",
            "age": 31,
            "city": "Los Angeles"
        });
        // After the update operation
        mongo_db
            .update_document(collection_name, record_id, updated_document.clone())
            .await
            .unwrap();

        // Verify updated document
        let updated_doc = mongo_db
            .get_document(collection_name, record_id)
            .await
            .unwrap()
            .expect("Document should exist");

        assert_eq!(updated_doc["name"], updated_document["name"]);
        assert_eq!(updated_doc["age"], updated_document["age"]);
        assert_eq!(updated_doc["city"], updated_document["city"]);

        let query: Value = json!({"_id": id});
        let queried_docs = mongo_db
            .query_documents(collection_name, query, None)
            .await
            .unwrap();
        assert_eq!(queried_docs.len(), 1);
        assert_eq!(queried_docs[0]["age"], json!(31));
        assert_eq!(queried_docs[0]["city"], json!("Los Angeles"));

        // Test deleting a document
        mongo_db
            .delete_document(collection_name, record_id)
            .await
            .unwrap();

        let deleted_doc = mongo_db.get_document(collection_name, record_id).await;

        match deleted_doc {
            Ok(doc) => assert_eq!(doc, None),
            Err(err) => error!("Failed to parse UserQuery: {}", err),
        }

        // Test deleting the collection
        mongo_db.delete_collection(collection_name).await.unwrap();
    }

    #[tokio::test]
    async fn test_sort_and_limit_functionality() {
        use crate::db::db_impl::{QueryOptions, SortOrderEnum};
        use std::collections::HashMap;

        let mongo_db = MongoDB::new().await;
        let collection_name = "test_sort_limit";

        // Clean up any existing collection first
        let _ = mongo_db.delete_collection(collection_name).await;

        // Create collection
        mongo_db.create_collection(collection_name).await.unwrap();

        // Insert multiple documents with different ages and names
        let documents = vec![
            json!({
                "name": "Alice",
                "age": 30,
                "score": 85
            }),
            json!({
                "name": "Bob",
                "age": 25,
                "score": 92
            }),
            json!({
                "name": "Charlie",
                "age": 35,
                "score": 78
            }),
            json!({
                "name": "Diana",
                "age": 28,
                "score": 95
            }),
            json!({
                "name": "Eve",
                "age": 32,
                "score": 88
            }),
        ];

        // Insert all documents
        for doc in documents {
            mongo_db
                .insert_document(collection_name, doc)
                .await
                .unwrap();
        }

        // Test sorting by age (ascending)
        let mut sort_by = HashMap::new();
        sort_by.insert("age".to_string(), SortOrderEnum::ASC);

        let query_options = QueryOptions {
            populate: None,
            sort_by: Some(sort_by),
            limit: None,
            skip: None,
        };

        let sorted_docs = mongo_db
            .query_documents(collection_name, json!({}), Some(query_options))
            .await
            .unwrap();

        info!(
            "Sorted docs by age ASC: {:?}",
            sorted_docs
                .iter()
                .map(|d| (d["name"].as_str(), d["age"].as_i64()))
                .collect::<Vec<_>>()
        );
        assert_eq!(sorted_docs.len(), 5);
        assert_eq!(sorted_docs[0]["name"], "Bob"); // age 25
        assert_eq!(sorted_docs[1]["name"], "Diana"); // age 28
        assert_eq!(sorted_docs[2]["name"], "Alice"); // age 30
        assert_eq!(sorted_docs[3]["name"], "Eve"); // age 32
        assert_eq!(sorted_docs[4]["name"], "Charlie"); // age 35

        // Test sorting by score (descending) with limit
        let mut sort_by = HashMap::new();
        sort_by.insert("score".to_string(), SortOrderEnum::DESC);

        let query_options = QueryOptions {
            populate: None,
            sort_by: Some(sort_by),
            limit: Some(3),
            skip: None,
        };

        let limited_docs = mongo_db
            .query_documents(collection_name, json!({}), Some(query_options))
            .await
            .unwrap();

        assert_eq!(limited_docs.len(), 3);
        assert_eq!(limited_docs[0]["name"], "Diana"); // score 95
        assert_eq!(limited_docs[1]["name"], "Bob"); // score 92
        assert_eq!(limited_docs[2]["name"], "Eve"); // score 88

        // Test skip and limit together
        let mut sort_by = HashMap::new();
        sort_by.insert("age".to_string(), SortOrderEnum::ASC);

        let query_options = QueryOptions {
            populate: None,
            sort_by: Some(sort_by),
            limit: Some(2),
            skip: Some(2),
        };

        let skipped_docs = mongo_db
            .query_documents(collection_name, json!({}), Some(query_options))
            .await
            .unwrap();

        assert_eq!(skipped_docs.len(), 2);
        assert_eq!(skipped_docs[0]["name"], "Alice"); // age 30 (3rd in order)
        assert_eq!(skipped_docs[1]["name"], "Eve"); // age 32 (4th in order)

        // Test single sort field (score DESC) to avoid HashMap ordering issues
        let mut sort_by = HashMap::new();
        sort_by.insert("score".to_string(), SortOrderEnum::DESC);

        let query_options = QueryOptions {
            populate: None,
            sort_by: Some(sort_by),
            limit: None,
            skip: None,
        };

        let score_sorted_docs = mongo_db
            .query_documents(collection_name, json!({}), Some(query_options))
            .await
            .unwrap();

        info!(
            "Sorted docs by score DESC: {:?}",
            score_sorted_docs
                .iter()
                .map(|d| (d["name"].as_str(), d["score"].as_i64()))
                .collect::<Vec<_>>()
        );
        assert_eq!(score_sorted_docs.len(), 5);
        // Should be sorted by score DESC
        assert_eq!(score_sorted_docs[0]["name"], "Diana"); // score 95
        assert_eq!(score_sorted_docs[1]["name"], "Bob"); // score 92

        // Clean up
        mongo_db.delete_collection(collection_name).await.unwrap();
    }

    #[cfg(test)]
    mod extended_json_tests {
        use super::*;
        use serde_json::json;

        #[test]
        fn test_extended_json_date_conversion() {
            let json_with_date = json!({
                "name": "John Doe",
                "created_at": { "$date": "2023-01-01T00:00:00Z" },
                "updated_at": { "$date": "2023-12-31T23:59:59Z" }
            });

            let bson_result = MongoDB::convert_value(json_with_date).unwrap();

            if let bson::Bson::Document(doc) = bson_result {
                assert_eq!(
                    doc.get("name").unwrap(),
                    &bson::Bson::String("John Doe".to_string())
                );
                assert!(matches!(
                    doc.get("created_at").unwrap(),
                    bson::Bson::DateTime(_)
                ));
                assert!(matches!(
                    doc.get("updated_at").unwrap(),
                    bson::Bson::DateTime(_)
                ));
            } else {
                panic!("Expected Document");
            }
        }

        #[test]
        fn test_extended_json_objectid_conversion() {
            let json_with_oid = json!({
                "user_id": { "$oid": "507f1f77bcf86cd799439011" },
                "name": "Jane Doe"
            });

            let bson_result = MongoDB::convert_value(json_with_oid).unwrap();

            if let bson::Bson::Document(doc) = bson_result {
                assert!(matches!(
                    doc.get("user_id").unwrap(),
                    bson::Bson::ObjectId(_)
                ));
                assert_eq!(
                    doc.get("name").unwrap(),
                    &bson::Bson::String("Jane Doe".to_string())
                );
            } else {
                panic!("Expected Document");
            }
        }

        #[test]
        fn test_regular_string_not_parsed_as_date() {
            let json_with_strings = json!({
                "iso_string": "2023-01-01T00:00:00Z",
                "regular_string": "hello world"
            });

            let bson_result = MongoDB::convert_value(json_with_strings).unwrap();

            if let bson::Bson::Document(doc) = bson_result {
                // Both should be treated as regular strings, not dates
                assert_eq!(
                    doc.get("iso_string").unwrap(),
                    &bson::Bson::String("2023-01-01T00:00:00Z".to_string())
                );
                assert_eq!(
                    doc.get("regular_string").unwrap(),
                    &bson::Bson::String("hello world".to_string())
                );
            } else {
                panic!("Expected Document");
            }
        }

        #[test]
        fn test_mixed_data_types() {
            let json_mixed = json!({
                "name": "Test User",
                "age": 25,
                "is_active": true,
                "created_at": { "$date": "2023-01-01T00:00:00Z" },
                "user_id": { "$oid": "507f1f77bcf86cd799439011" },
                "tags": ["rust", "mongodb", "developer"],
                "metadata": {
                    "version": "1.0",
                    "last_login": { "$date": "2023-12-31T12:00:00Z" }
                }
            });

            let bson_result = MongoDB::convert_value(json_mixed).unwrap();

            if let bson::Bson::Document(doc) = bson_result {
                assert_eq!(
                    doc.get("name").unwrap(),
                    &bson::Bson::String("Test User".to_string())
                );
                assert_eq!(doc.get("age").unwrap(), &bson::Bson::Int64(25));
                assert_eq!(doc.get("is_active").unwrap(), &bson::Bson::Boolean(true));
                assert!(matches!(
                    doc.get("created_at").unwrap(),
                    bson::Bson::DateTime(_)
                ));
                assert!(matches!(
                    doc.get("user_id").unwrap(),
                    bson::Bson::ObjectId(_)
                ));
                assert!(matches!(doc.get("tags").unwrap(), bson::Bson::Array(_)));

                if let bson::Bson::Document(metadata) = doc.get("metadata").unwrap() {
                    assert_eq!(
                        metadata.get("version").unwrap(),
                        &bson::Bson::String("1.0".to_string())
                    );
                    assert!(matches!(
                        metadata.get("last_login").unwrap(),
                        bson::Bson::DateTime(_)
                    ));
                }
            } else {
                panic!("Expected Document");
            }
        }
    }
}
