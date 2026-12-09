use super::Project;
use crate::{parser::{self, ComponentMetadata}, primitives::{self, Definition, StyleOverride}, templates};
use serde::Serialize;
use std::{collections::BTreeMap,path::Path};

#[derive(Clone,Debug,Serialize)]
pub struct ComponentEntry {
    pub source: String,
    pub metadata: ComponentMetadata,
}

#[derive(Clone,Debug,Serialize)]
pub struct TemplateEntry {
    pub id: String,
    pub title: String,
    pub description: String,
    pub formats: Vec<String>,
}

#[derive(Debug,Serialize)]
pub struct Registry {
    pub primitives: &'static [Definition],
    pub components: Vec<ComponentEntry>,
    pub templates: Vec<TemplateEntry>,
}

impl Registry {
    pub fn templates() -> Result<Vec<TemplateEntry>,String> {
        Ok(templates::list()?.into_iter().map(|m|TemplateEntry{id:m.id,title:m.title,description:m.description,formats:m.formats}).collect())
    }

    pub fn discover(project:&Project) -> Result<Self,String> {
        let mut components=Vec::new();
        for (file,metadata) in parser::inspect_project_components(project.entry(),project.root())? {
            let source=file.strip_prefix(project.root()).map_err(|_|"Component outside project")?
                .to_str().ok_or("Invalid component source path")?.replace('\\',"/");
            components.push(ComponentEntry{source,metadata});
        }
        Ok(Self{primitives:primitives::CATALOG,components,templates:Self::templates()?})
    }

    pub fn invocation(&self,name:&str,values:&BTreeMap<String,String>) -> Result<String,String>{
        let component=self.components.iter().find(|c|c.metadata.name==name).ok_or("Unknown project component")?;
        parser::component_invocation(&component.metadata,values)
    }
}

/// Apply one typed patch to an existing TOML text buffer, never to disk.
/// Formatting/comments are normalized by toml::Value; the UI must disclose
/// this and leave the updated buffer unsaved for review. Null removes a field.
pub fn edit_primitive_style(source:&str,id:&str,property:&str,value:Option<&str>) -> Result<String,String>{
    if source.len()>crate::parser::scope::MAX_TEXT {return Err("Theme exceeds 1 MiB".into());}
    let definition=primitives::definition(id).ok_or("Unknown primitive")?;
    if !definition.properties.contains(&property) {return Err("Unsupported primitive property".into());}
    let mut root:toml::Table=toml::from_str(source).map_err(|e|e.to_string())?;
    let all=root.entry("primitives".to_owned()).or_insert_with(||toml::Value::Table(toml::Table::new()))
        .as_table_mut().ok_or("Invalid primitives table")?;
    let style=all.entry(id.to_owned()).or_insert_with(||toml::Value::Table(toml::Table::new()))
        .as_table_mut().ok_or("Invalid primitive style table")?;
    if let Some(value)=value {
        if value.len()>100 {return Err("Style value too long".into());}
        let parsed=if matches!(property,"color"|"background"|"border_color") {
            let channels=value.split(',').map(|c| c.trim().parse::<u8>().map(|n|toml::Value::Integer(i64::from(n))))
                .collect::<Result<Vec<_>,_>>().map_err(|_|"Expected RGB bytes separated by commas")?;
            if channels.len()!=3 {return Err("Expected exactly three RGB channels".into());}
            toml::Value::Array(channels)
        } else {
            let n=value.trim().parse::<f64>().map_err(|_|"Expected a numeric length in points")?;
            if !n.is_finite(){return Err("Length must be finite".into());}
            toml::Value::Float(n)
        };
        style.insert(property.to_owned(),parsed);
    }else{style.remove(property);}
    let patch:StyleOverride=toml::Value::Table(style.clone()).try_into().map_err(|e:toml::de::Error|e.to_string())?;
    patch.validate(id)?;
    let raw=toml::to_string_pretty(&root).map_err(|e|e.to_string())?;
    if raw.len()>crate::parser::scope::MAX_TEXT{return Err("Theme exceeds 1 MiB".into());}
    Ok(raw)
}

pub(crate) fn create_from_template(id:&str,destination:&Path)->Result<Project,String>{
    Project::open(&templates::create_builtin(id,destination)?)
}
