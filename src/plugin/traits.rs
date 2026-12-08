use std::collections::HashMap;

pub trait Plugin {
    fn name(&self) -> &str;
    fn process(&self, data: &HashMap<String, String>) -> String;
}

// Example plugin (for future use)
pub struct StatBlockPlugin;

impl Plugin for StatBlockPlugin {
    fn name(&self) -> &str {
        "statblock"
    }
    
    fn process(&self, data: &HashMap<String, String>) -> String {
        let name = data.get("name").cloned().unwrap_or_default();
        let ac = data.get("ac").cloned().unwrap_or_default();
        let hp = data.get("hp").cloned().unwrap_or_default();
        
        format!(
            r#"<section class="stat-block">
<h3>{}</h3>
<p class="stat-meta">AC: {} | HP: {}</p>
</section>"#,
            name, ac, hp
        )
    }
}