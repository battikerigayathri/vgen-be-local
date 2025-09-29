use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub enum IndexType {
    Flat,
    Int8Flat,
    Int4Flat,
    Hnsw,
    Int8HNSW,
    Int4HNSW,
    BbqHnsw,
    BbqFlat,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub enum Similarity {
    Cosine,
    Euclidean,
    Jaccard,
    Hamming,
    DotProduct,
    Manhattan,
    L2Norm,
}
#[derive(Debug, Clone, PartialEq)]
pub struct CollectionOptions {
    pub similarity: Similarity, //TODO: use enum and validate the request
    pub index_type: IndexType,
    pub index_collection: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct VectorRecord {
    pub id: Uuid,
    pub vector: Vec<f32>,
    pub payload: Option<Value>,
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct SearchResult {
    pub id: Uuid,
    pub score: f32,
    pub payload: Option<Value>,
}

// TODO: Add more methods to the trait to manage collections, such as deleting or updating them
#[async_trait]
#[allow(dead_code)]
pub trait VectorDb {
    async fn create_collection(
        &self,
        name: &str,
        vector_size: usize,
        options: CollectionOptions,
    ) -> anyhow::Result<()>;
    async fn collection_exists(&self, name: &str) -> anyhow::Result<bool>;
    async fn insert_vector(&self, collection: &str, record: VectorRecord) -> anyhow::Result<()>;
    async fn bulk_insert(&self, collection: &str, records: Vec<VectorRecord>)
    -> anyhow::Result<()>;
    async fn search(
        &self,
        collection: &str,
        query_vector: Vec<f32>,
        top_k: usize,
    ) -> anyhow::Result<Vec<SearchResult>>;

    async fn hybrid_search(
        &self,
        collection: &str,
        query_vector: Vec<f32>,
        metadata_query: Option<Value>,
        top_k: usize,
        vector_weight: f32,
        metadata_weight: f32,
    ) -> anyhow::Result<Vec<SearchResult>>;

    async fn vector_free_search(
        &self,
        collection: &str,
        query: Value,
    ) -> anyhow::Result<Vec<SearchResult>>;
}
