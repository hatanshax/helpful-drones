//! Plain data to and from Godot's variants. Boards, facts and orders keep the names they have everywhere else.

use godot::builtin::{VarArray, VarDictionary, Variant, VariantType};
use godot::meta::ToGodot;
use serde_json::{Map, Number, Value};

pub fn to_variant(v: &Value) -> Variant {
    match v {
        Value::Null => Variant::nil(),
        Value::Bool(b) => b.to_variant(),
        Value::Number(n) => n.as_i64().filter(|_| !n.is_f64()).map_or_else(|| n.as_f64().unwrap_or(0.0).to_variant(), |i| i.to_variant()),
        Value::String(s) => s.as_str().to_variant(),
        Value::Array(a) => a.iter().map(to_variant).collect::<VarArray>().to_variant(),
        Value::Object(o) => {
            let mut d = VarDictionary::new();
            for (k, v) in o {
                d.set(k.as_str(), &to_variant(v));
            }
            d.to_variant()
        }
    }
}

pub fn to_value(v: &Variant) -> Value {
    match v.get_type() {
        VariantType::BOOL => Value::Bool(v.to()),
        VariantType::INT => Value::Number(v.to::<i64>().into()),
        VariantType::FLOAT => Number::from_f64(v.to()).map_or(Value::Null, Value::Number),
        VariantType::STRING | VariantType::STRING_NAME => Value::String(v.to_string()),
        VariantType::ARRAY => Value::Array(v.to::<VarArray>().iter_shared().map(|x| to_value(&x)).collect()),
        VariantType::DICTIONARY => {
            let d: VarDictionary = v.to();
            Value::Object(d.iter_shared().map(|(k, x)| (k.to_string(), to_value(&x))).collect::<Map<_, _>>())
        }
        _ => Value::Null,
    }
}
