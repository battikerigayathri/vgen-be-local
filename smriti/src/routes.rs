use crate::db::db_impl::{CollectionManager, DocumentManager, QueryOptions};

use super::db::mongo::MongoDB;
use super::vec_db::vec_impl::{VectorDb, VectorRecord};
use axum::{
    extract::{Json, State},
    http::StatusCode,
    response::IntoResponse,
};

use serde::{Deserialize, Serialize};

use std::sync::Arc;
use uuid::Uuid;

// Assuming CollectionOptions, Similarity, and IndexType are defined in vec_db module
use super::vec_db::vec_impl::{CollectionOptions, IndexType, Similarity};
use tracing::{debug, error, info};
#[derive(Clone)]
pub struct AppState {
    pub vector: Arc<dyn VectorDb + Send + Sync>,
    pub db: Arc<MongoDB>,
}

#[derive(Deserialize)]
pub struct CreateVectorCollectionRequest {
    #[serde(rename = "collectionName")]
    pub collection_name: String,
    #[serde(rename = "vectorSize")]
    pub vector_size: u64,
}

#[derive(Serialize)]
pub struct CreateCollectionResponse {
    pub message: String,
}

#[derive(Serialize)]
pub struct PayloadResponse {
    pub data: serde_json::Value,
}

#[derive(Deserialize, Debug)]
pub struct InsertVectorRecord {
    #[serde(rename = "collectionName")]
    pub collection_name: String,
    pub vector: Vec<f32>,
    pub payload: serde_json::Value,
}

#[derive(Deserialize, Debug)]
pub struct BulkInsertVectorRecord {
    #[serde(rename = "collectionName")]
    pub collection_name: String,
    pub vectors: Vec<VectorData>,
}

#[derive(Deserialize, Debug)]
pub struct VectorData {
    pub vector: Vec<f32>,
    pub payload: serde_json::Value,
}

#[derive(Deserialize, Debug)]
pub struct HybridQueryVectorRecordRequest {
    #[serde(rename = "collectionName")]
    pub collection_name: String,
    #[serde(rename = "queryVector")]
    pub query_vector: Vec<f32>,
    #[serde(rename = "metadataQuery")]
    pub metadata_query: Option<serde_json::Value>,
    #[serde(rename = "vectorWeight")]
    pub vector_weight: f32,
    #[serde(rename = "metadataWeight")]
    pub metadata_weight: f32,
    #[serde(rename = "topK")]
    pub top_k: usize,
}

#[derive(Deserialize, Debug)]
pub struct VectorFreeSearch {
    #[serde(rename = "collectionName")]
    pub collection_name: String,
    pub query: serde_json::Value,
}

#[derive(Deserialize, Debug)]
pub struct QueryVectorRecordRequest {
    #[serde(rename = "collectionName")]
    pub collection_name: String,
    pub query_vector: Vec<f32>,
    pub top_k: usize,
}

#[derive(Deserialize, Debug)]
pub struct CreateCollectionRequest {
    #[serde(rename = "collectionName")]
    pub collection_name: String,
}

#[derive(Deserialize, Debug)]
pub struct CreateRecordRequest {
    #[serde(rename = "collectionName")]
    pub collection_name: String,
    pub payload: serde_json::Value,
}

#[derive(Deserialize, Debug)]
pub struct GetRecordRequest {
    #[serde(rename = "collectionName")]
    pub collection_name: String,
    #[serde(rename = "recordId")]
    pub record_id: String,
}

#[derive(Deserialize, Debug)]
pub struct UpdateRecordRequest {
    #[serde(rename = "collectionName")]
    pub collection_name: String,
    #[serde(rename = "recordId")]
    pub record_id: String,
    pub document: serde_json::Value,
}

#[derive(Deserialize, Debug)]
pub struct QueryRecordsRequest {
    #[serde(rename = "documentQueries")]
    pub document_queries: Vec<DocumentQuery>,
}

#[derive(Deserialize, Debug)]
pub struct DocumentQuery {
    #[serde(rename = "collectionName")]
    pub collection_name: String,
    pub query: serde_json::Value,
    pub options: Option<QueryOptions>,
}

// #[derive(Serialize, Deserialize, Debug)]
// pub struct QueryOptions {
//     populate: Option<Vec<PopulateOptions>>,
// }

// #[derive(Serialize, Deserialize, Debug)]
// pub struct PopulateOptions {
//     pub path: String,
//     pub from: String
// }
pub struct Routes;

impl Routes {
    pub async fn create_vec_collection(
        State(state): State<AppState>,
        payload: Result<
            Json<CreateVectorCollectionRequest>,
            axum::extract::rejection::JsonRejection,
        >,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse CreateCollectionRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to parse body {}", e),
                    }),
                )
                    .into_response();
            }
        };

        let collection_name = payload.collection_name;
        let vector_size = payload.vector_size;
        debug!("Creating collection");
        debug!("Collection Name: {:?}", &collection_name);
        debug!("Vector Size: {:?}", &vector_size);
        let options = CollectionOptions {
            similarity: Similarity::Cosine,
            index_type: IndexType::BbqHnsw,
            index_collection: true,
        };
        // Call the create_collection method on the vector database
        if let Err(e) = state
            .vector
            .create_collection(&collection_name, vector_size as usize, options)
            .await
        {
            error!("Failed to create collection: {}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to create collection: {}", e),
            )
                .into_response();
        }
        debug!("Collection created successfully");
        (
            StatusCode::CREATED,
            Json(CreateCollectionResponse {
                message: format!("Collection {} created successfully", collection_name),
            }),
        )
            .into_response()
    }

    pub async fn insert_vector(
        State(state): State<AppState>,
        payload: Result<Json<InsertVectorRecord>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse VectorRecord: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to parse body {}", e),
                    }),
                )
                    .into_response();
            }
        };
        debug!("Inserting vector");
        debug!("Payload: {:?}", &payload);
        let vector_record = VectorRecord {
            id: Uuid::new_v4(),
            vector: payload.vector.clone(),
            payload: Some(payload.payload.clone()),
        };
        match state
            .vector
            .insert_vector(&payload.collection_name, vector_record)
            .await
        {
            Ok(_) => (),
            Err(e) => {
                error!("Failed to insert vector: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to insert vector: {}", e),
                    }),
                )
                    .into_response();
            }
        };
        (
            StatusCode::OK,
            Json(CreateCollectionResponse {
                message: "Insert vector endpoint".to_string(),
            }),
        )
            .into_response()
    }

    pub async fn bulk_insert_vector(
        State(state): State<AppState>,
        payload: Result<Json<BulkInsertVectorRecord>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse BulkInsertVectorRecord: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to parse body {}", e),
                    }),
                )
                    .into_response();
            }
        };

        if payload.vectors.is_empty() {
            return (
                StatusCode::BAD_REQUEST,
                Json(CreateCollectionResponse {
                    message: "No vectors provided for bulk insert".to_string(),
                }),
            )
                .into_response();
        }

        let vectors_count = payload.vectors.len();
        debug!("Bulk inserting {} vectors", vectors_count);
        debug!("Collection: {}", &payload.collection_name);

        let mut vector_records = Vec::new();
        for vector_data in payload.vectors {
            let vector_record = VectorRecord {
                id: Uuid::new_v4(),
                vector: vector_data.vector,
                payload: Some(vector_data.payload),
            };
            vector_records.push(vector_record);
        }

        match state
            .vector
            .bulk_insert(&payload.collection_name, vector_records)
            .await
        {
            Ok(_) => (),
            Err(e) => {
                error!("Failed to bulk insert vectors: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to bulk insert vectors: {}", e),
                    }),
                )
                    .into_response();
            }
        };

        (
            StatusCode::OK,
            Json(CreateCollectionResponse {
                message: format!("Successfully bulk inserted {} vectors", vectors_count),
            }),
        )
            .into_response()
    }

    pub async fn query_vector_record(
        State(state): State<AppState>,
        payload: Result<Json<QueryVectorRecordRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to get vector record: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to get vector record: {}", e),
                    }),
                )
                    .into_response();
            }
        };
        debug!("query vector record");
        debug!("Payload: {:?}", &payload);
        let query_record = state
            .vector
            .search(
                &payload.collection_name,
                payload.query_vector,
                payload.top_k,
            )
            .await
            .unwrap_or_else(|_| vec![]);
        (
            StatusCode::OK,
            Json(PayloadResponse {
                data: match serde_json::to_value(query_record) {
                    Ok(value) => value,
                    Err(e) => {
                        error!("Failed to serialize document: {}", e);
                        return (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(CreateCollectionResponse {
                                message: format!("Failed to serialize document: {}", e),
                            }),
                        )
                            .into_response();
                    }
                },
            }),
        )
            .into_response()
    }

    pub async fn query_vector_record_hybrid(
        State(state): State<AppState>,
        payload: Result<
            Json<HybridQueryVectorRecordRequest>,
            axum::extract::rejection::JsonRejection,
        >,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to get vector record: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to get vector record: {}", e),
                    }),
                )
                    .into_response();
            }
        };
        info!("Payload: {:?}", &payload);
        let query_record = state
            .vector
            .hybrid_search(
                &payload.collection_name,
                payload.query_vector,
                payload.metadata_query,
                payload.top_k,
                payload.vector_weight,
                payload.metadata_weight,
            )
            .await
            .unwrap_or_else(|_| vec![]);
        (
            StatusCode::OK,
            Json(PayloadResponse {
                data: match serde_json::to_value(query_record) {
                    Ok(value) => value,
                    Err(e) => {
                        error!("Failed to serialize document: {}", e);
                        return (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(CreateCollectionResponse {
                                message: format!("Failed to serialize document: {}", e),
                            }),
                        )
                            .into_response();
                    }
                },
            }),
        )
            .into_response()
    }

    pub async fn query_vector_free_search(
        State(state): State<AppState>,
        payload: Result<Json<VectorFreeSearch>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to get vector record: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to get vector record: {}", e),
                    }),
                )
                    .into_response();
            }
        };
        info!("Payload: {:?}", &payload);
        let query_record = state
            .vector
            .vector_free_search(&payload.collection_name, payload.query)
            .await
            .unwrap_or_else(|_| vec![]);
        (
            StatusCode::OK,
            Json(PayloadResponse {
                data: match serde_json::to_value(query_record) {
                    Ok(value) => value,
                    Err(e) => {
                        error!("Failed to serialize document: {}", e);
                        return (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(CreateCollectionResponse {
                                message: format!("Failed to serialize document: {}", e),
                            }),
                        )
                            .into_response();
                    }
                },
            }),
        )
            .into_response()
    }

    pub async fn create_collection(
        State(state): State<AppState>,
        payload: Result<Json<CreateCollectionRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse CreateCollectionRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to parse body {}", e),
                    }),
                )
                    .into_response();
            }
        };
        let collection_name = payload.collection_name;
        debug!("Creating collection");
        debug!("Collection Name: {:?}", &collection_name);
        let mongo_collection = state.db.create_collection(&collection_name).await;
        match mongo_collection {
            Ok(_) => {
                debug!("Collection created successfully");
            }
            Err(e) => {
                error!("Failed to create collection: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to create collection: {}", e),
                    }),
                )
                    .into_response();
            }
        };
        debug!("Collection created successfully");
        (
            StatusCode::CREATED,
            Json(CreateCollectionResponse {
                message: format!("Collection {} created successfully", collection_name),
            }),
        )
            .into_response()
    }
    pub async fn create_record(
        State(state): State<AppState>,
        payload: Result<Json<CreateRecordRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse CreateRecordRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to parse body {}", e),
                    }),
                )
                    .into_response();
            }
        };
        let collection_name = payload.collection_name;
        debug!("Creating record");
        debug!("Collection Name: {:?}", &collection_name);
        let mongo_collection = state
            .db
            .insert_document(&collection_name, payload.payload)
            .await;
        match mongo_collection {
            Ok(_) => {
                debug!("Record created successfully");
            }
            Err(e) => {
                error!("Failed to create record: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to create record: {}", e),
                    }),
                )
                    .into_response();
            }
        };
        debug!("Record created successfully");
        let responses = mongo_collection.unwrap();
        (
            StatusCode::CREATED,
            Json(PayloadResponse {
                data: match serde_json::to_value(responses) {
                    Ok(value) => value,
                    Err(e) => {
                        error!("Failed to serialize document: {}", e);
                        return (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(CreateCollectionResponse {
                                message: format!("Failed to serialize document: {}", e),
                            }),
                        )
                            .into_response();
                    }
                },
            }),
        )
            .into_response()
    }
    pub async fn get_record(
        State(state): State<AppState>,
        payload: Result<Json<GetRecordRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse CreateRecordRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to parse body {}", e),
                    }),
                )
                    .into_response();
            }
        };
        let collection_name = payload.collection_name;
        let record_id = payload.record_id;
        debug!("Creating record");
        debug!("Collection Name: {:?}", &collection_name);
        let record_id = match mongodb::bson::oid::ObjectId::parse_str(&record_id) {
            Ok(id) => id,
            Err(e) => {
                error!("Invalid record ID: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Invalid record ID: {}", e),
                    }),
                )
                    .into_response();
            }
        };
        let mongo_collection = state.db.get_document(&collection_name, record_id).await;
        (
            StatusCode::CREATED,
            Json(PayloadResponse {
                data: match mongo_collection {
                    Ok(Some(doc)) => match serde_json::to_value(doc) {
                        Ok(value) => value,
                        Err(e) => {
                            error!("Failed to serialize document: {}", e);
                            return (
                                StatusCode::INTERNAL_SERVER_ERROR,
                                Json(CreateCollectionResponse {
                                    message: format!("Failed to serialize document: {}", e),
                                }),
                            )
                                .into_response();
                        }
                    },
                    Ok(None) => {
                        return (
                            StatusCode::NOT_FOUND,
                            Json(CreateCollectionResponse {
                                message: "Document not found".to_string(),
                            }),
                        )
                            .into_response();
                    }
                    Err(e) => {
                        error!("Failed to get document: {}", e);
                        return (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(CreateCollectionResponse {
                                message: format!("Failed to get document: {}", e),
                            }),
                        )
                            .into_response();
                    }
                },
            }),
        )
            .into_response()
    }
    pub async fn query_records(
        State(state): State<AppState>,
        payload: Result<Json<QueryRecordsRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse query records body: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to parse body {}", e),
                    }),
                )
                    .into_response();
            }
        };
        let mut responses = Vec::new();
        for col_rec in &payload.document_queries {
            let collection_name = &col_rec.collection_name;
            let record_id = &col_rec.query;
            debug!("Creating record");
            debug!("Collection Name: {:?}", &collection_name);

            let query = match serde_json::to_value(record_id) {
                Ok(q) => q,
                Err(e) => {
                    error!("Invalid Query: {}", e);
                    return (
                        StatusCode::BAD_REQUEST,
                        Json(CreateCollectionResponse {
                            message: format!("Invalid Query: {}", e),
                        }),
                    )
                        .into_response();
                }
            };

            let mongo_collection = state
                .db
                .query_documents(&collection_name, query, col_rec.options.clone())
                .await;
            match mongo_collection {
                Ok(docs) => responses.push(docs),
                Err(e) => {
                    error!(
                        "Failed to query documents from collection {}: {}",
                        collection_name, e
                    );
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(CreateCollectionResponse {
                            message: format!(
                                "Failed to query documents from collection {}: {}",
                                collection_name, e
                            ),
                        }),
                    )
                        .into_response();
                }
            }
        }

        (
            StatusCode::OK,
            Json(PayloadResponse {
                data: match serde_json::to_value(responses) {
                    Ok(value) => value,
                    Err(e) => {
                        error!("Failed to serialize document: {}", e);
                        return (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(CreateCollectionResponse {
                                message: format!("Failed to serialize document: {}", e),
                            }),
                        )
                            .into_response();
                    }
                },
            }),
        )
            .into_response()
    }

    pub async fn delete_record(
        State(state): State<AppState>,
        payload: Result<Json<GetRecordRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse delete record request: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to parse body {}", e),
                    }),
                )
                    .into_response();
            }
        };
        let collection_name = payload.collection_name;
        let record_id = payload.record_id;
        let record_id = match mongodb::bson::oid::ObjectId::parse_str(&record_id) {
            Ok(id) => id,
            Err(e) => {
                error!("Invalid record ID: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Invalid record ID: {}", e),
                    }),
                )
                    .into_response();
            }
        };
        match state.db.delete_document(&collection_name, record_id).await {
            Ok(_) => (
                StatusCode::OK,
                Json(PayloadResponse {
                    data: serde_json::json!({"message": "Record deleted successfully"}),
                }),
            )
                .into_response(),
            Err(e) => {
                error!("Failed to delete document: {}", e);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to delete document: {}", e),
                    }),
                )
                    .into_response()
            }
        }
    }

    pub async fn update_record(
        State(state): State<AppState>,
        payload: Result<Json<UpdateRecordRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse delete record request: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to parse body {}", e),
                    }),
                )
                    .into_response();
            }
        };
        let collection_name = payload.collection_name;
        let record_id = payload.record_id;
        let record_id = match mongodb::bson::oid::ObjectId::parse_str(&record_id) {
            Ok(id) => id,
            Err(e) => {
                error!("Invalid record ID: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(CreateCollectionResponse {
                        message: format!("Invalid record ID: {}", e),
                    }),
                )
                    .into_response();
            }
        };
        match state
            .db
            .update_document(&collection_name, record_id, payload.document)
            .await
        {
            Ok(_) => (
                StatusCode::OK,
                Json(PayloadResponse {
                    data: serde_json::json!({"message": "Record updated successfully"}),
                }),
            )
                .into_response(),
            Err(e) => {
                error!("Failed to update document: {}", e);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(CreateCollectionResponse {
                        message: format!("Failed to update document: {}", e),
                    }),
                )
                    .into_response()
            }
        }
    }
}
