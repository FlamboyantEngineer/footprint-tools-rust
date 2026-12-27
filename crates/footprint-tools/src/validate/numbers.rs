//! Visits every number of a value that serde can write, with the path to it.

use std::fmt::{self, Display, Write as _};

use serde::ser::{self, Serialize};

use super::MAX_VALUE;
use crate::Error;

/// Every number of `v` is finite and of a possible size. The error is at the path to one that is
/// not, such as `lands.lands[2].x`, or at the dimension that it is a value of.
pub(super) fn check<T: Serialize>(v: &T) -> Result<(), Error> {
    let mut path = String::new();
    v.serialize(Walk { path: &mut path }).map_err(|e| {
        let dim = path
            .rsplit_once('.')
            .filter(|(_, value)| ["min", "nom", "max"].contains(value));
        Error::field(dim.map_or(path.as_str(), |(row, _)| row), e.0)
    })
}

#[derive(Debug)]
struct Refused(String);

impl Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

impl ser::Error for Refused {
    fn custom<T: Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

type Checked = Result<(), Refused>;

/// One value, which stands at `path`.
struct Walk<'a> {
    path: &'a mut String,
}

/// A list or table whose members are being visited.
struct Inside<'a> {
    path: &'a mut String,
    /// Length of the path of the list or table itself.
    end: usize,
    /// Index of the next item of a list.
    next: usize,
    /// Key of the next value of a map.
    key: String,
}

impl<'a> Walk<'a> {
    fn inside(self) -> Inside<'a> {
        Inside {
            end: self.path.len(),
            path: self.path,
            next: 0,
            key: String::new(),
        }
    }

    /// The members of an enum variant, which stand under its name.
    fn variant(self, name: &str) -> Inside<'a> {
        push_key(self.path, name);
        self.inside()
    }
}

impl Inside<'_> {
    fn item<T: Serialize + ?Sized>(&mut self, v: &T) -> Checked {
        let _ = write!(self.path, "[{}]", self.next);
        self.next += 1;
        self.visit(v)
    }

    fn field<T: Serialize + ?Sized>(&mut self, key: &str, v: &T) -> Checked {
        push_key(self.path, key);
        self.visit(v)
    }

    fn visit<T: Serialize + ?Sized>(&mut self, v: &T) -> Checked {
        v.serialize(Walk { path: self.path })?;
        self.path.truncate(self.end);
        Ok(())
    }
}

fn push_key(path: &mut String, key: &str) {
    if !path.is_empty() {
        path.push('.');
    }
    path.push_str(key);
}

/// Values that hold no measure.
macro_rules! pass {
    ($($method:ident($value:ty)),* $(,)?) => {
        $(fn $method(self, _: $value) -> Checked {
            Ok(())
        })*
    };
}

impl<'a> ser::Serializer for Walk<'a> {
    type Ok = ();
    type Error = Refused;
    type SerializeSeq = Inside<'a>;
    type SerializeTuple = Inside<'a>;
    type SerializeTupleStruct = Inside<'a>;
    type SerializeTupleVariant = Inside<'a>;
    type SerializeMap = Inside<'a>;
    type SerializeStruct = Inside<'a>;
    type SerializeStructVariant = Inside<'a>;

    // Whole numbers are counts, which have limits of their own.
    pass!(
        serialize_bool(bool),
        serialize_i8(i8),
        serialize_i16(i16),
        serialize_i32(i32),
        serialize_i64(i64),
        serialize_u8(u8),
        serialize_u16(u16),
        serialize_u32(u32),
        serialize_u64(u64),
        serialize_char(char),
        serialize_str(&str),
        serialize_bytes(&[u8]),
        serialize_unit_struct(&'static str),
    );

    fn serialize_f32(self, v: f32) -> Checked {
        self.serialize_f64(v.into())
    }

    fn serialize_f64(self, v: f64) -> Checked {
        let path = self.path;
        if !v.is_finite() {
            return Err(Refused(format!("{path} is {v}, not a finite number")));
        }
        if v.abs() > MAX_VALUE {
            return Err(Refused(format!("{path} is {v}: at most {MAX_VALUE}")));
        }
        Ok(())
    }

    fn serialize_none(self) -> Checked {
        Ok(())
    }

    fn serialize_some<T: Serialize + ?Sized>(self, v: &T) -> Checked {
        v.serialize(self)
    }

    fn serialize_unit(self) -> Checked {
        Ok(())
    }

    fn serialize_unit_variant(self, _: &'static str, _: u32, _: &'static str) -> Checked {
        Ok(())
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(self, _: &'static str, v: &T) -> Checked {
        v.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        v: &T,
    ) -> Checked {
        self.inside().field(name, v)
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<Inside<'a>, Refused> {
        Ok(self.inside())
    }

    fn serialize_tuple(self, _: usize) -> Result<Inside<'a>, Refused> {
        Ok(self.inside())
    }

    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Inside<'a>, Refused> {
        Ok(self.inside())
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        _: usize,
    ) -> Result<Inside<'a>, Refused> {
        Ok(self.variant(name))
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Inside<'a>, Refused> {
        Ok(self.inside())
    }

    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Inside<'a>, Refused> {
        Ok(self.inside())
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        _: usize,
    ) -> Result<Inside<'a>, Refused> {
        Ok(self.variant(name))
    }
}

macro_rules! list {
    ($($kind:ident::$method:ident),* $(,)?) => {
        $(impl ser::$kind for Inside<'_> {
            type Ok = ();
            type Error = Refused;

            fn $method<T: Serialize + ?Sized>(&mut self, v: &T) -> Checked {
                self.item(v)
            }

            fn end(self) -> Checked {
                Ok(())
            }
        })*
    };
}

list!(
    SerializeSeq::serialize_element,
    SerializeTuple::serialize_element,
    SerializeTupleStruct::serialize_field,
    SerializeTupleVariant::serialize_field,
);

macro_rules! table {
    ($($kind:ident),*) => {
        $(impl ser::$kind for Inside<'_> {
            type Ok = ();
            type Error = Refused;

            fn serialize_field<T: Serialize + ?Sized>(
                &mut self,
                key: &'static str,
                v: &T,
            ) -> Checked {
                self.field(key, v)
            }

            fn end(self) -> Checked {
                Ok(())
            }
        })*
    };
}

table!(SerializeStruct, SerializeStructVariant);

impl ser::SerializeMap for Inside<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Checked {
        let text = serde_json::to_string(key).map_err(ser::Error::custom)?;
        text.trim_matches('"').clone_into(&mut self.key);
        Ok(())
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, v: &T) -> Checked {
        let key = std::mem::take(&mut self.key);
        self.field(&key, v)
    }

    fn end(self) -> Checked {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde::Serialize;

    use super::check;

    #[derive(Serialize)]
    enum Shape {
        Round(f64),
        Box { x: f64 },
        Pair(f64, f64),
    }

    #[derive(Serialize)]
    struct All {
        list: Vec<Option<f64>>,
        map: BTreeMap<String, [f64; 2]>,
        shapes: Vec<Shape>,
        count: usize,
    }

    fn all() -> All {
        All {
            list: vec![Some(1.0), None, Some(-1000.0)],
            map: [("A".to_owned(), [0.0, 2.0])].into(),
            shapes: vec![
                Shape::Round(1.0),
                Shape::Box { x: 1.0 },
                Shape::Pair(1.0, 2.0),
            ],
            count: 100_000,
        }
    }

    /// The message about `v`, or nothing when it is accepted.
    fn message(v: &All) -> String {
        let Err(e) = check(v) else {
            return String::new();
        };
        let (at, text) = (e.at().expect("a path"), e.to_string());
        assert!(text.contains(&format!("{at} is ")), "{at}: {text}");
        text
    }

    #[test]
    fn a_number_out_of_range_is_named_by_its_path() {
        assert_eq!(message(&all()), "");
        let mut v = all();
        v.list[2] = Some(f64::NAN);
        assert!(message(&v).ends_with("list[2] is NaN, not a finite number"));
        let mut v = all();
        v.map.insert("B".to_owned(), [0.0, 1000.5]);
        assert!(message(&v).ends_with("map.B[1] is 1000.5: at most 1000"));
        for (shape, path) in [
            (Shape::Round(2000.0), "shapes[0].Round"),
            (Shape::Box { x: 2000.0 }, "shapes[0].Box.x"),
            (Shape::Pair(0.0, 2000.0), "shapes[0].Pair[1]"),
        ] {
            let mut v = all();
            v.shapes[0] = shape;
            assert!(message(&v).ends_with(&format!("{path} is 2000: at most 1000")));
        }
    }
}
