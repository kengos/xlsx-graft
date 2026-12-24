//! The skill methods of the `io.modelcontextprotocol/skills` extension.
//! `skills/list` answers with the skills [`xlsx_graft_reference`] embeds, and
//! `skills/get` with the one whose `SKILL.md` has the URI `params.uri`. The
//! files of a skill are read with `resources/read` (resources.rs).

use crate::rpc::{INVALID_PARAMS, RpcError};
use serde_json::{Value, json};
use xlsx_graft_reference::{Skill, skill, skills};

/// The `skills/list` result: the entry of every embedded skill.
pub(crate) fn list() -> Value {
    json!({ "skills": skills().iter().map(entry).collect::<Vec<_>>() })
}

/// The `skills/get` result: the entry of the skill whose `SKILL.md` has the
/// URI `params.uri`.
///
/// A `params` with no string `uri`, and a `uri` that is not the URI of the
/// `SKILL.md` of a skill, are `INVALID_PARAMS` errors. Neither error message
/// holds `params.uri`.
pub(crate) fn get(params: &Value) -> Result<Value, RpcError> {
    let uri = params
        .get("uri")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::new(INVALID_PARAMS, "skills/get needs a string `uri`"))?;
    let skill = skill(uri).map_err(|_| RpcError::new(INVALID_PARAMS, "skill not found"))?;
    Ok(json!({ "skill": entry(skill) }))
}

/// One skill in the form `skills/list` and `skills/get` answer with: the URI
/// of its `SKILL.md`, the front matter of that file and, for every file of the
/// skill, the URI, digest and size.
fn entry(skill: &Skill) -> Value {
    let resources: Vec<Value> = skill
        .files()
        .iter()
        .map(|file| json!({ "uri": file.uri(), "digest": file.digest(), "size": file.size() }))
        .collect();
    json!({
        "uri": skill.uri(),
        "frontmatter": {
            "name": skill.frontmatter().name(),
            "description": skill.frontmatter().description(),
        },
        "resources": resources,
    })
}
