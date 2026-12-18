//! Which engine runs each capability (S003-R2, R5, R10).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use mediapp_workflow::{CapabilityDescription, Catalog, Unavailable, UnavailableCode, Work};

use crate::Engine;

/// One engine per capability, the default, held for this launch only. A
/// workflow names the capability; the registry decides the engine (S003-R2).
#[derive(Clone, Default)]
pub struct Registry {
    capabilities: BTreeMap<String, Entry>,
}

#[derive(Clone)]
struct Entry {
    description: CapabilityDescription,
    engine: Arc<dyn Engine>,
}

impl Registry {
    pub fn new() -> Self {
        Registry::default()
    }

    /// Makes the engine the default for every capability it runs, replacing
    /// the engine that ran it before.
    pub fn register(&mut self, engine: Arc<dyn Engine>) {
        for description in engine.capabilities() {
            self.capabilities.insert(
                description.id.clone(),
                Entry {
                    description: description.clone(),
                    engine: Arc::clone(&engine),
                },
            );
        }
    }

    /// The engine that runs a capability.
    pub fn engine(&self, capability: &str) -> Option<&Arc<dyn Engine>> {
        self.capabilities.get(capability).map(|entry| &entry.engine)
    }

    /// The kind of work of a capability's steps, as its engine declares it;
    /// processor work when it declares none (S003-R10).
    pub fn work(&self, capability: &str) -> Option<Work> {
        self.capabilities
            .get(capability)
            .map(|entry| entry.description.work)
    }

    /// The ids of every capability the registry knows.
    pub fn capability_ids(&self) -> impl Iterator<Item = &str> {
        self.capabilities.keys().map(String::as_str)
    }
}

impl Catalog for Registry {
    fn description(&self, capability: &str) -> Option<&CapabilityDescription> {
        self.capabilities
            .get(capability)
            .map(|entry| &entry.description)
    }

    /// A capability whose engine reports it unavailable is the "no engine
    /// available" case of S003-R5.
    fn available(&self, capability: &str) -> Result<(), Unavailable> {
        match self.capabilities.get(capability) {
            Some(entry) => entry.engine.available(capability),
            None => Err(Unavailable::new(
                UnavailableCode::NoEngine,
                "no engine runs it",
            )),
        }
    }
}

impl fmt::Debug for Registry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.capabilities.keys()).finish()
    }
}
