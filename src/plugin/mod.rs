mod traits;

pub use traits::*;

use std::collections::HashMap;

pub struct PluginRegistry {
    plugins: HashMap<String, Box<dyn Plugin>>,
}

impl PluginRegistry {
    pub fn new() -> Self {
        Self {
            plugins: HashMap::new(),
        }
    }
    
    pub fn register<P: Plugin + 'static>(&mut self, plugin: P) {
        self.plugins.insert(plugin.name().to_string(), Box::new(plugin));
    }
    
    pub fn has_plugin(&self, name: &str) -> bool {
        self.plugins.contains_key(name)
    }
    
    pub fn get_plugin(&self, name: &str) -> Option<&Box<dyn Plugin>> {
        self.plugins.get(name)
    }
    
    pub fn process_block(&self, plugin_name: &str, data: &HashMap<String, String>) -> Option<String> {
        self.plugins.get(plugin_name).map(|p| p.process(data))
    }
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self::new()
    }
}