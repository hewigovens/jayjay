use jayjay_core::review_view;
use jayjay_review::ReviewStore;
use serde_json::Value;
use wasm_bindgen::prelude::*;

/// The shared review session over review state the host keeps as JSON.
#[wasm_bindgen]
pub struct ReviewSession(review_view::ReviewSession);

#[wasm_bindgen]
impl ReviewSession {
    #[wasm_bindgen(constructor)]
    pub fn new(bundle_json: &str) -> Result<ReviewSession, JsError> {
        Self::parse(bundle_json).map_err(|error| JsError::new(&error))
    }

    pub fn overview(&self, state: &str) -> Result<String, JsError> {
        self.describe(state)
            .map(|value| value.to_string())
            .map_err(|error| JsError::new(&error))
    }

    pub fn apply(&self, action: &str, state: &str) -> Result<String, JsError> {
        self.mutate(action, state)
            .map_err(|error| JsError::new(&error))
    }

    pub fn load_file(&mut self, index: usize, before: &str, after: &str) -> Result<(), JsError> {
        self.load(index, before, after)
            .map_err(|error| JsError::new(&error))
    }

    pub fn load_file_bytes(
        &mut self,
        index: usize,
        before: Option<Vec<u8>>,
        after: Option<Vec<u8>>,
    ) -> Result<(), JsError> {
        self.load_bytes(index, before.as_deref(), after.as_deref())
            .map_err(|error| JsError::new(&error))
    }

    pub fn file_view(&self, index: usize, requested_view: &str) -> Result<String, JsError> {
        self.describe_file_view(index, requested_view)
            .map(|value| value.to_string())
            .map_err(|error| JsError::new(&error))
    }

    pub fn file_review(
        &self,
        index: usize,
        state: &str,
        ignore_whitespace: bool,
    ) -> Result<String, JsError> {
        self.file_state(index, state, ignore_whitespace)
            .map(|value| value.to_string())
            .map_err(|error| JsError::new(&error))
    }
}

/// The same operations for native callers, which cannot create `JsError`s.
impl ReviewSession {
    pub fn parse(bundle_json: &str) -> Result<Self, String> {
        review_view::ReviewSession::parse(bundle_json).map(Self)
    }

    pub fn load(&mut self, index: usize, before: &str, after: &str) -> Result<(), String> {
        self.0.load(index, before, after)
    }

    pub fn load_bytes(
        &mut self,
        index: usize,
        before: Option<&[u8]>,
        after: Option<&[u8]>,
    ) -> Result<(), String> {
        self.0.load_bytes(index, before, after)
    }

    pub fn describe_file_view(&self, index: usize, requested_view: &str) -> Result<Value, String> {
        self.0.describe_file_view(index, requested_view)
    }

    pub fn describe(&self, state: &str) -> Result<Value, String> {
        self.0.describe(&store(state)?)
    }

    pub fn file_state(
        &self,
        index: usize,
        state: &str,
        ignore_whitespace: bool,
    ) -> Result<Value, String> {
        self.0.file_state(index, &store(state)?, ignore_whitespace)
    }

    pub fn mutate(&self, action: &str, state: &str) -> Result<String, String> {
        let action = serde_json::from_str(action).map_err(|error| error.to_string())?;
        let mut store = store(state)?;
        self.0.mutate(action, &mut store)?;
        store.snapshot_json().map_err(|error| error.to_string())
    }
}

fn store(state: &str) -> Result<ReviewStore, String> {
    ReviewStore::in_memory_from_json(state).map_err(|error| error.to_string())
}
