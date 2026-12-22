//! Reading a language's texts from its file's table, into a struct with a field for each.
//!
//! serde's derive would do it, and did, but it writes one function with a branch and a slot
//! for every field, and the optimiser's work on that grows far faster than the fields do:
//! with 376 texts in the admin UI, it was over half an hour of every release build. Here
//! each field is a call of its own, so one more text costs no more than the last.

use toml::{Table, Value};

/// What a field can be: a text, or a struct of them.
pub trait Read: Sized {
    /// Reads the value at `path`. If it's wrong, says so in `wrong`, unless something was
    /// already, and makes do without it.
    fn read(value: Option<Value>, path: &str, wrong: &mut Option<String>) -> Self;
}

impl Read for String {
    fn read(value: Option<Value>, path: &str, wrong: &mut Option<String>) -> Self {
        match value {
            Some(Value::String(text)) => return text,
            Some(other) => wrong.get_or_insert_with(|| {
                format!("`{path}` should be a text, not {}", other.type_str())
            }),
            None => wrong.get_or_insert_with(|| format!("missing field `{path}`")),
        };
        String::new()
    }
}

/// A table while a struct's fields are taken from it.
pub struct Fields<'a> {
    table: Table,
    path: &'a str,
    wrong: &'a mut Option<String>,
}

impl<'a> Fields<'a> {
    pub fn new(value: Option<Value>, path: &'a str, wrong: &'a mut Option<String>) -> Self {
        let table = match value {
            Some(Value::Table(table)) => table,
            Some(other) => {
                wrong.get_or_insert_with(|| {
                    format!("`{path}` should be a table, not {}", other.type_str())
                });
                Table::new()
            }
            None => {
                wrong.get_or_insert_with(|| format!("missing field `{path}`"));
                Table::new()
            }
        };
        Self { table, path, wrong }
    }

    // Never inlined: a copy of it for every field is what this module is to avoid.
    #[inline(never)]
    pub fn take<T: Read>(&mut self, name: &str) -> T {
        T::read(self.table.remove(name), &self.at(name), self.wrong)
    }

    /// Whatever no field took is wrong too, most likely misspelt.
    pub fn finish(self) {
        if let Some(name) = self.table.keys().next() {
            let path = self.at(name);
            self.wrong
                .get_or_insert_with(|| format!("unknown field `{path}`"));
        }
    }

    fn at(&self, name: &str) -> String {
        match self.path {
            "" => name.to_owned(),
            path => format!("{path}.{name}"),
        }
    }
}

/// Reads a struct of texts from a table that has every one of them and no others.
pub fn read<T: Read>(table: Table) -> Result<T, String> {
    let mut wrong = None;
    let read = T::read(Some(Value::Table(table)), "", &mut wrong);
    wrong.map_or(Ok(read), Err)
}

/// Makes a struct of texts one that can be read, each field by its own name.
macro_rules! readable {
    (
        $(#[$about:meta])*
        pub struct $name:ident {
            $($(#[$note:meta])* pub $field:ident: $kind:ty,)*
        }
    ) => {
        $(#[$about])*
        pub struct $name {
            $($(#[$note])* pub $field: $kind,)*
        }

        impl $crate::i18n::read::Read for $name {
            fn read(
                value: Option<toml::Value>,
                path: &str,
                wrong: &mut Option<String>,
            ) -> Self {
                let mut fields = $crate::i18n::read::Fields::new(value, path, wrong);
                let read = Self {
                    $($field: fields.take(stringify!($field)),)*
                };
                fields.finish();
                read
            }
        }
    };
}
pub(super) use readable;

#[cfg(test)]
mod tests {
    use super::*;

    readable! {
        #[derive(Debug, PartialEq)]
        pub struct Page {
            pub title: String,
            pub mail: Mail,
        }
    }

    readable! {
        #[derive(Debug, PartialEq)]
        pub struct Mail {
            pub subject: String,
        }
    }

    fn page(file: &str) -> Result<Page, String> {
        read(file.parse().unwrap())
    }

    #[test]
    fn every_field_is_read_by_its_name() {
        let mail = Mail {
            subject: "Hi".into(),
        };
        let title = "Party".into();
        assert_eq!(
            page("mail.subject = 'Hi'\ntitle = 'Party'"),
            Ok(Page { title, mail })
        );
    }

    #[test]
    fn what_is_wrong_is_said_with_where() {
        for (file, wrong) in [
            ("title = 'Party'", "missing field `mail`"),
            ("title = 'Party'\n[mail]", "missing field `mail.subject`"),
            (
                "title = 'Party'\nmail.subject = 'Hi'\nmail.typo = 'x'",
                "unknown field `mail.typo`",
            ),
            (
                "title = 1\nmail.subject = 'Hi'",
                "`title` should be a text, not integer",
            ),
            (
                "title = 'Party'\nmail = 'Hi'",
                "`mail` should be a table, not string",
            ),
        ] {
            assert_eq!(page(file), Err(wrong.to_owned()));
        }
    }
}
