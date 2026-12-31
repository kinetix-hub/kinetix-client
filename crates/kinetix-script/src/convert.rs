// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_ui::Value;

/// Tables inside tables; one that contains itself would never end.
const DEEPEST: usize = 16;

pub fn to_script(lua: &mlua::Lua, value: &Value) -> mlua::Result<mlua::Value> {
    Ok(match value {
        Value::Nil => mlua::Value::Nil,
        Value::Bool(value) => mlua::Value::Boolean(*value),
        Value::Number(number) => mlua::Value::Number(*number),
        Value::Text(text) => mlua::Value::String(lua.create_string(text)?),
        Value::List(list) => {
            let table = lua.create_table_with_capacity(list.len(), 0)?;
            for item in list {
                table.raw_push(to_script(lua, item)?)?;
            }
            mlua::Value::Table(table)
        }
        Value::Map(map) => {
            let table = lua.create_table_with_capacity(0, map.len())?;
            for (key, item) in map {
                table.raw_set(key.as_str(), to_script(lua, item)?)?;
            }
            mlua::Value::Table(table)
        }
    })
}

pub fn from_script(value: mlua::Value) -> mlua::Result<Value> {
    convert(value, 0)
}

fn convert(value: mlua::Value, depth: usize) -> mlua::Result<Value> {
    if depth > DEEPEST {
        return Err(mlua::Error::runtime("the table has too many tables inside each other"));
    }
    Ok(match value {
        mlua::Value::Nil => Value::Nil,
        mlua::Value::Boolean(value) => Value::Bool(value),
        mlua::Value::Integer(number) => Value::Number(number as f64),
        mlua::Value::Number(number) => Value::Number(number),
        mlua::Value::String(text) => Value::Text(text.to_str()?.to_owned()),
        mlua::Value::Table(table) => {
            // An empty table is a list, as nothing says what it is.
            if table.raw_len() > 0 || table.is_empty() {
                let items = table.sequence_values::<mlua::Value>();
                Value::List(items.map(|item| convert(item?, depth + 1)).collect::<mlua::Result<_>>()?)
            } else {
                let items = table.pairs::<String, mlua::Value>().map(|pair| {
                    let (key, item) = pair?;
                    Ok((key, convert(item, depth + 1)?))
                });
                Value::Map(items.collect::<mlua::Result<_>>()?)
            }
        }
        other => return Err(mlua::Error::runtime(format!("a {} cannot be kept", other.type_name()))),
    })
}
