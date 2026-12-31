//! Tools for the map that is open in the editor of the game. They ask the game itself, over a local
//! port: see `src/game/agent_link.rs`.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{json, Value};

use crate::sculpt;

/// Widest picture that is sent to the agent.
const WIDEST: u32 = 1024;

fn folder() -> PathBuf {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("WIEL_LINK_DIR").unwrap_or_else(|| {
        var("LOCALAPPDATA").or_else(|| var("XDG_RUNTIME_DIR")).or_else(|| var("HOME").map(|h| h.join(".cache"))).unwrap_or_else(std::env::temp_dir).join("WielRTS")
    })
}

const CLOSED: &str = "the game is not open in the editor. Ask the author to open Wiel RTS and a map: Esc, MY MAPS, EDIT";

/// Asks the game that is open. The error is a text for the agent.
fn ask(verb: &str, with: &Value) -> Result<Value, String> {
    let notice = std::fs::read_to_string(folder().join("agent_link.json")).map_err(|_| CLOSED)?;
    let notice: Value = serde_json::from_str(&notice).map_err(|_| CLOSED)?;
    let port = notice["port"].as_u64().and_then(|p| u16::try_from(p).ok()).ok_or(CLOSED)?;
    let mut game = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).map_err(|_| CLOSED)?;
    let failed = |e: std::io::Error| format!("the link with the game failed: {e}");
    game.set_read_timeout(Some(Duration::from_secs(60))).map_err(failed)?;
    writeln!(game, "{}", json!({ "key": notice["key"], "do": verb, "with": with })).map_err(failed)?;
    let mut line = String::new();
    BufReader::new(&game).read_line(&mut line).map_err(failed)?;
    let answer: Value = serde_json::from_str(&line).map_err(|_| "the game closed the link without an answer".to_string())?;
    if answer["ok"] == true {
        return Ok(answer["result"].clone());
    }
    let errors: Vec<&str> = answer["errors"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    Err(format!("Nothing changed on the map:\n- {}", errors.join("\n- ")))
}

/// Content of the answer to one of these tools, or `None` if it is not one of them.
pub fn call(name: &str, args: &Value) -> Option<Result<Vec<Value>, String>> {
    if name == "map_make_model" {
        return Some(make_model(args).map(|v| vec![json!({ "type": "text", "text": v.to_string() })]));
    }
    let verb = match name {
        "map_get" => "map",
        "map_list_assets" => "assets",
        "map_get_selection" => "selection",
        "map_validate_patch" => "check",
        "map_apply_patch" => "apply",
        "map_undo_patch" => "undo",
        "map_play_test" => "play",
        "map_capture" => "capture",
        "map_show" => "show",
        _ => return None,
    };
    Some(ask(verb, args).and_then(|v| {
        let text = json!({ "type": "text", "text": v.to_string() });
        if verb != "capture" {
            return Ok(vec![text]);
        }
        Ok(vec![picture(v["png"].as_str().unwrap_or(""))?, text])
    }))
}

/// Sculpts a model and hands it to the game, or takes one away.
fn make_model(args: &Value) -> Result<Value, String> {
    if args["remove"].is_string() {
        return ask("model", &json!({ "remove": args["remove"] }));
    }
    let name = args["name"].as_str().unwrap_or("");
    // It becomes the name of a file
    if name.is_empty() || name.len() > 24 || !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
        return Err("'name' takes up to 24 small letters, numbers and _".into());
    }
    // A game that is not there says so before the slow part
    ask("map", &Value::Null)?;
    let mut recipe = args["sculpt"].clone();
    let doc = recipe.as_object_mut().ok_or("it needs 'sculpt': an object with 'looks' and 'parts'. Read studio_docs_cat sculpt")?;
    doc.insert("name".into(), json!("Model"));
    doc.insert("kind".into(), json!("kit"));
    doc.remove("plan");
    let folder = folder().join("models");
    let failed = |e: std::io::Error| format!("{}: {e}", folder.display());
    std::fs::create_dir_all(&folder).map_err(failed)?;
    let ir = serde_json::from_value(recipe.clone()).map_err(|e| format!("'sculpt' cannot be read: {e}"))?;
    let began = std::time::Instant::now();
    // A formula that breaks the sculptor does not take the tools with it
    let made = std::panic::catch_unwind(|| sculpt::kit::pack(&sculpt::model(ir, &folder, &sculpt::Cache::none())?));
    let glb = made.map_err(|_| "the sculptor could not make that model".to_string())??;
    let seconds = began.elapsed().as_secs_f32();
    std::fs::write(folder.join(format!("{name}.glb")), glb).map_err(failed)?;
    std::fs::write(folder.join(format!("{name}.json")), recipe.to_string()).map_err(failed)?;
    let mut card = json!({ "name": name });
    for key in ["label", "solid", "stops_bullets"] {
        if !args[key].is_null() {
            card[key] = args[key].clone();
        }
    }
    let mut answer = ask("model", &card)?;
    answer["seconds"] = json!((seconds * 10.0).round() / 10.0);
    Ok(answer)
}

fn picture(path: &str) -> Result<Value, String> {
    let bad = |e: image::ImageError| format!("the picture cannot be read: {e}");
    let mut img = image::open(path).map_err(bad)?;
    if img.width() > WIDEST {
        img = img.resize(WIDEST, WIDEST, image::imageops::FilterType::Triangle);
    }
    let mut jpg = Vec::new();
    img.to_rgb8().write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 85)).map_err(bad)?;
    Ok(json!({ "type": "image", "mimeType": "image/jpeg", "data": base64(&jpg) }))
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (c.get(1).copied().unwrap_or(0) as u32) << 8 | c.get(2).copied().unwrap_or(0) as u32;
        for k in 0..4 {
            out.push(if k <= c.len() { LETTERS[(n >> (18 - 6 * k)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

pub fn definitions() -> Vec<Value> {
    let tool = |name: &str, about: &str, schema: Value| json!({ "name": name, "description": about, "inputSchema": schema });
    let nothing = || json!({ "type": "object", "properties": {} });
    let points = json!({ "type": "array", "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 } });
    let entity = json!({
        "type": "object",
        "required": ["id", "type"],
        "additionalProperties": false,
        "properties": {
            "id": { "type": "string", "description": "Yours, stable and unique: sending the same id again replaces that entry." },
            "type": { "enum": ["prop", "unit", "squad", "scatter", "line", "terrain_op", "environment"], "description": "scatter: woods and rocks over a zone, up to 600 models. line: fences and walls along a path" },
            "pos": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3, "description": "[x, y, z] in meters; y is the height over the ground, usually 0" },
            "yaw_deg": { "type": "number", "description": "0 looks to +z, 90 to +x, 180 to the north (-z)" },
            "prefab": { "type": "string", "description": "prop: a name of map_list_assets" },
            "prefabs": { "type": "array", "items": { "type": "string" }, "description": "scatter and line: models to choose from; repeat a name to use it more" },
            "spacing": { "type": "number", "description": "scatter: meters between models, 5 if missing. line: length of each model if missing" },
            "clumps": { "type": "number", "description": "scatter: 0 even, 1 thick patches with clearings" },
            "vary": { "type": "number", "description": "scatter and line: how much sizes differ, 0 to 0.5" },
            "seed": { "type": "integer" },
            "curve": { "type": "boolean", "description": "bends path or polygon softly through its points: use it for roads, rivers and lakes" },
            "ragged": { "type": "number", "description": "meters that the edge of the zone wanders, so that it looks natural" },
            "rough": { "type": "number", "description": "terrain_op: meters of bumps" },
            "scale": { "type": "number", "description": "prop" },
            "unit": { "type": "string", "description": "unit and squad: a name of map_list_assets. Lights, fires, structures and things to pick up are units too" },
            "count": { "type": "integer", "description": "squad: 1 to 40" },
            "hp": { "type": "integer", "description": "percentage of the usual health, 25 to 1000" },
            "weapon": { "type": "string" },
            "mags": { "type": "integer" }, "grenades": { "type": "integer" }, "medkits": { "type": "integer" },
            "op": { "enum": ["surface", "raise", "lower", "level", "lake"], "description": "terrain_op" },
            "surface": { "type": "string", "description": "terrain_op: texture, also together with another op" },
            "height": { "type": "number", "description": "terrain_op: meters" },
            "feather": { "type": "number", "description": "terrain_op: meters of slope from the edge, 4 if missing" },
            "polygon": points, "path": points,
            "width": { "type": "number", "description": "with 'path': roads and rivers" },
            "radius": { "type": "number", "description": "terrain_op: circle around pos. squad: how far it spreads" },
            "set": { "type": "object", "description": "environment: {\"rain\": 0.6, \"hour\": 21, \"sky\": \"storm\"}" },
            "source_proxy_id": { "type": "string" }, "built_from": { "type": "string" }, "group": { "type": "string" }, "note": { "type": "string" }, "locked": { "type": "boolean" }
        }
    });
    let patch = json!({
        "type": "object",
        "properties": {
            "upsert": { "type": "array", "items": entity },
            "remove": { "type": "array", "items": { "type": "string" }, "description": "ids of your entries, or of a whole squad" }
        }
    });
    vec![
        tool("map_get", "The map open in the Wiel RTS editor: size, relief, settings, what the author placed, and your own layer. Call it first.", nothing()),
        tool("map_list_assets", "Every prefab, unit, weapon, surface and setting that a patch can name.", nothing()),
        tool("map_get_selection", "What the author means by 'this' and 'here': what is selected, where the mouse was and where the view looks.", nothing()),
        tool("map_validate_patch", "Says what is wrong with a patch without applying it.", patch.clone()),
        tool("map_apply_patch", "Changes your layer of the open map. The author sees it at once and can undo it with Ctrl+Z. All of it is applied, or nothing. You cannot change what the author placed. The author saves the map, not you.", patch),
        tool("map_make_model", "Sculpts a model for the open map and adds it to its palette at once: use it when no prefab fits. The answer has the 'prefab' to place with map_apply_patch. The same name again replaces it everywhere on the map. Up to 24 for each map; they are saved with it. Look at it with map_capture.", json!({
            "type": "object",
            "properties": {
                "name": { "type": "string", "description": "small letters, numbers and _" },
                "label": { "type": "string", "description": "text of its button, up to 12 letters" },
                "sculpt": { "type": "object", "description": "{looks, parts, fields, curves} as studio_docs_cat 'sculpt' says. Meters; y = 0 is the ground; the front looks to +z; the origin in the middle. Cells of 0.02 to 0.08; 30000 triangles at most, 3000 or less if there will be many. Example: {\"looks\":{\"oak\":{\"base\":\"#7A5A3A\",\"layers\":[{\"tone\":\"1 + noise(30, 1)*0.2\"}]}},\"parts\":[{\"source\":{\"from\":\"box\",\"size\":[2,0.1,0.3],\"round\":0.02},\"at\":[0,0.5,0],\"look\":\"oak\",\"material\":\"wood\"}]}" },
                "solid": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3, "description": "box in meters that nobody walks through; the whole model if missing, [0,0,0] for nothing" },
                "stops_bullets": { "type": "boolean", "description": "true if missing" },
                "remove": { "type": "string", "description": "instead of the rest: prefab of a model that was never placed" }
            }
        })),
        tool("map_undo_patch", "Takes back your last patch, if the author did nothing after it.", nothing()),
        tool("map_capture", "Picture of the open map from your own camera; the view of the author does not move. Look at it after each change.", json!({
            "type": "object",
            "properties": {
                "view": { "enum": ["top", "angle"], "description": "top: from above, north up" },
                "center": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "[x, z]; where the author looks if missing" },
                "across": { "type": "number", "description": "meters that fit in the height of the picture, 60 if missing" },
                "from_deg": { "type": "number", "description": "angle: side from where it looks, 0 is from the south" }
            }
        })),
        tool("map_show", "Flies your drone to a place and shows a short text beside it, so that the author sees where you are and what you are about to do. Use it before each step.", json!({
            "type": "object",
            "properties": {
                "center": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "[x, z]" },
                "across": { "type": "number", "description": "meters of the zone, 30 if missing" },
                "say": { "type": "string", "description": "up to 70 letters, in English capitals on the screen" }
            }
        })),
        tool("map_play_test", "Starts the battle on the map, or finishes it and goes back to the editor with everything as before.", json!({
            "type": "object", "required": ["action"], "properties": { "action": { "enum": ["start", "finish"] } }
        })),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_of_base64_are_right() {
        assert_eq!([&b""[..], b"f", b"fo", b"foo", b"foobar"].map(base64), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYmFy"]);
    }

    #[test]
    fn every_tool_has_an_order() {
        for d in definitions() {
            let name = d["name"].as_str().unwrap();
            assert!(name.starts_with("map_") && d["inputSchema"]["type"] == "object", "{name}");
        }
        assert!(call("studio_doctor", &Value::Null).is_none());
    }
}
