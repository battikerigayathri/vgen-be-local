use async_trait::async_trait;
use mongodb::bson::oid::ObjectId;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

// Define a trait for collection management
#[async_trait]
#[allow(dead_code)]
pub trait CollectionManager {
    async fn create_collection(&self, name: &str) -> anyhow::Result<()>;
    async fn delete_collection(&self, name: &str) -> anyhow::Result<()>;
    async fn collection_exists(&self, name: &str) -> anyhow::Result<bool>;
    async fn list_collections(&self) -> anyhow::Result<Vec<String>>;
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct QueryOptions {
    pub populate: Option<Vec<PopulateOptions>>,
    #[serde(rename = "sortBy")]
    pub sort_by: Option<HashMap<String, SortOrderEnum>>,
    pub limit: Option<u64>,
    pub skip: Option<u64>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "UPPERCASE")]
pub enum SortOrderEnum {
    DESC,
    ASC,
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PopulateOptions {
    pub path: String,
    pub from: String,
    pub options: Option<Box<QueryOptions>>,
}
// Define a trait for document management within a collection
#[async_trait]
#[allow(dead_code)]
pub trait DocumentManager {
    async fn insert_document(&self, collection: &str, document: Value) -> anyhow::Result<Value>; // Return the ID of the inserted document
    async fn get_document(&self, collection: &str, id: ObjectId) -> anyhow::Result<Option<Value>>;
    async fn update_document(
        &self,
        collection: &str,
        id: ObjectId,
        document: Value,
    ) -> anyhow::Result<()>;
    async fn delete_document(&self, collection: &str, id: ObjectId) -> anyhow::Result<()>;
    async fn query_documents(
        &self,
        collection: &str,
        query: Value,
        options: Option<QueryOptions>,
    ) -> anyhow::Result<Vec<Value>>; // Return a list of documents matching the query
}

// Define a core struct that combines both functionalities
#[allow(dead_code)]
pub struct DbCore<T: CollectionManager + DocumentManager> {
    pub manager: T,
}
#[allow(dead_code)]
impl<T: CollectionManager + DocumentManager> DbCore<T> {
    pub fn new(manager: T) -> Self {
        DbCore { manager }
    }
}
