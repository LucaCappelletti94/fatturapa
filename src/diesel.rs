//! Column mappings of every [`Document`](crate::Document) for `diesel`.
//!
//! A document stores in a text or a binary column of each backend its
//! feature enables, and in an [`Xml`] column on `PostgreSQL`, as the XML
//! [`Document::to_writer`](crate::Document::to_writer) writes, and loads by
//! parsing the column back. The column holds the document as this crate
//! writes it, so the bytes of a received file, which its SDI `Hash` and its
//! signature cover, belong in a binary column of their own.

#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
use ::diesel::backend::Backend;
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-sqlite",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
use ::diesel::deserialize;
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
use ::diesel::query_builder::bind_collector::RawBytesBindCollector;
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
use ::diesel::serialize::{self, IsNull, Output};

/// The `PostgreSQL` `xml` type.
#[cfg(feature = "diesel-postgres")]
#[derive(
    Debug, Clone, Copy, Default, ::diesel::sql_types::SqlType, ::diesel::query_builder::QueryId,
)]
#[diesel(postgres_type(oid = 142, array_oid = 143))]
pub struct Xml;

/// Writes `document` into the bind buffer of a backend whose binds are raw
/// bytes.
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
pub(crate) fn write<D: crate::Document, DB>(
    document: &D,
    out: &mut Output<'_, '_, DB>,
) -> serialize::Result
where
    for<'c> DB: Backend<BindCollector<'c> = RawBytesBindCollector<DB>>,
{
    document.to_writer(out)?;
    Ok(IsNull::No)
}

/// Reads a document from the text of a text column.
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-sqlite",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
pub(crate) fn read_text<D: crate::Document>(text: &str) -> deserialize::Result<D> {
    Ok(D::from_xml_str(text)?)
}

/// Reads a document from the bytes of a binary or `xml` column, decoding the
/// `encoding` its declaration names.
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-sqlite",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
pub(crate) fn read_bytes<D: crate::Document>(bytes: &[u8]) -> deserialize::Result<D> {
    Ok(D::from_xml_slice(bytes)?)
}

/// Implements the column mappings of the document struct `$document` on
/// every backend whose feature is enabled. The `codegen` crate invokes it
/// after the struct of every root element.
macro_rules! impl_sql {
    ($document:ident) => {
        #[cfg(feature = "diesel-postgres")]
        $crate::diesel::impl_sql!(@raw_bytes $document, ::diesel::pg::Pg);
        #[cfg(feature = "diesel-postgres")]
        impl ::diesel::serialize::ToSql<$crate::diesel::Xml, ::diesel::pg::Pg> for $document {
            fn to_sql<'b>(
                &'b self,
                out: &mut ::diesel::serialize::Output<'b, '_, ::diesel::pg::Pg>,
            ) -> ::diesel::serialize::Result {
                $crate::diesel::write(self, out)
            }
        }
        #[cfg(feature = "diesel-postgres")]
        impl ::diesel::deserialize::FromSql<$crate::diesel::Xml, ::diesel::pg::Pg> for $document {
            fn from_sql(value: ::diesel::pg::PgValue<'_>) -> ::diesel::deserialize::Result<Self> {
                $crate::diesel::read_bytes(value.as_bytes())
            }
        }
        #[cfg(feature = "diesel-mysql")]
        $crate::diesel::impl_sql!(@raw_bytes $document, ::diesel::mysql::Mysql);
        #[cfg(feature = "diesel-mariadb")]
        $crate::diesel::impl_sql!(@raw_bytes $document, ::diesel::mariadb::Mariadb);
        #[cfg(feature = "diesel-sqlite")]
        impl ::diesel::serialize::ToSql<::diesel::sql_types::Text, ::diesel::sqlite::Sqlite>
            for $document
        {
            fn to_sql<'b>(
                &'b self,
                out: &mut ::diesel::serialize::Output<'b, '_, ::diesel::sqlite::Sqlite>,
            ) -> ::diesel::serialize::Result {
                out.set_value($crate::Document::to_xml_string(self)?);
                Ok(::diesel::serialize::IsNull::No)
            }
        }
        #[cfg(feature = "diesel-sqlite")]
        impl ::diesel::serialize::ToSql<::diesel::sql_types::Binary, ::diesel::sqlite::Sqlite>
            for $document
        {
            fn to_sql<'b>(
                &'b self,
                out: &mut ::diesel::serialize::Output<'b, '_, ::diesel::sqlite::Sqlite>,
            ) -> ::diesel::serialize::Result {
                out.set_value($crate::Document::to_xml_vec(self)?);
                Ok(::diesel::serialize::IsNull::No)
            }
        }
        // `SQLite` lends its text only lossily decoded, so the text is copied
        // into a `String`, which fails on bytes that are not UTF-8.
        #[cfg(feature = "diesel-sqlite")]
        impl ::diesel::deserialize::FromSql<::diesel::sql_types::Text, ::diesel::sqlite::Sqlite>
            for $document
        {
            fn from_sql(
                value: ::diesel::sqlite::SqliteValue<'_, '_, '_>,
            ) -> ::diesel::deserialize::Result<Self> {
                let text = <String as ::diesel::deserialize::FromSql<
                    ::diesel::sql_types::Text,
                    ::diesel::sqlite::Sqlite,
                >>::from_sql(value)?;
                $crate::diesel::read_text(&text)
            }
        }
        #[cfg(feature = "diesel-sqlite")]
        impl ::diesel::deserialize::FromSql<::diesel::sql_types::Binary, ::diesel::sqlite::Sqlite>
            for $document
        {
            fn from_sql(
                mut value: ::diesel::sqlite::SqliteValue<'_, '_, '_>,
            ) -> ::diesel::deserialize::Result<Self> {
                $crate::diesel::read_bytes(value.read_blob())
            }
        }
    };
    (@raw_bytes $document:ident, $backend:ty) => {
        impl ::diesel::serialize::ToSql<::diesel::sql_types::Text, $backend> for $document {
            fn to_sql<'b>(
                &'b self,
                out: &mut ::diesel::serialize::Output<'b, '_, $backend>,
            ) -> ::diesel::serialize::Result {
                $crate::diesel::write(self, out)
            }
        }
        impl ::diesel::serialize::ToSql<::diesel::sql_types::Binary, $backend> for $document {
            fn to_sql<'b>(
                &'b self,
                out: &mut ::diesel::serialize::Output<'b, '_, $backend>,
            ) -> ::diesel::serialize::Result {
                $crate::diesel::write(self, out)
            }
        }
        impl ::diesel::deserialize::FromSql<::diesel::sql_types::Text, $backend> for $document {
            fn from_sql(
                value: <$backend as ::diesel::backend::Backend>::RawValue<'_>,
            ) -> ::diesel::deserialize::Result<Self> {
                $crate::diesel::read_text(::std::str::from_utf8(value.as_bytes())?)
            }
        }
        impl ::diesel::deserialize::FromSql<::diesel::sql_types::Binary, $backend> for $document {
            fn from_sql(
                value: <$backend as ::diesel::backend::Backend>::RawValue<'_>,
            ) -> ::diesel::deserialize::Result<Self> {
                $crate::diesel::read_bytes(value.as_bytes())
            }
        }
    };
}

pub(crate) use impl_sql;
