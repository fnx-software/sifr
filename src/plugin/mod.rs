mod traits;

pub use traits::*;

use std::collections::HashMap;

pub struct PluginRegistry {
    plugins: HashMap<String, Box<dyn Plugin>>,
    script_components: bool,
    primitive_styles: crate::primitives::PrimitiveStyles,
}

impl PluginRegistry {
    pub fn new() -> Self {
        Self {
            plugins: HashMap::new(),
            script_components: false,
            primitive_styles: Default::default(),
        }
    }
    
    /// Explicit opt-in for trusted, bounded local component programs.
    pub fn with_script_components(mut self, allow: bool) -> Self {
        self.script_components = allow;
        self
    }

    pub(crate) fn allows_script_components(&self) -> bool { self.script_components }

    /// Explicit native-host registration. This does not load external code.
    pub fn register_primitive_styles(&mut self, styles: &crate::primitives::PrimitiveStyles) -> Result<(), String> {
        self.primitive_styles.overlay(styles)
    }

    pub(crate) fn primitive_styles(&self) -> &crate::primitives::PrimitiveStyles { &self.primitive_styles }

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
