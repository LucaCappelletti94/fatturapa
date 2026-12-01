//! Every document type stores in a text, a binary and a nullable column of
//! each `diesel` backend, and in an `xml` column on `PostgreSQL`, and loads
//! back equal to the document stored.
//!
//! The `PostgreSQL`, `MySQL` and `MariaDB` tests connect to the scratch
//! database named by `FATTURAPA_POSTGRES_URL`, `FATTURAPA_MYSQL_URL` and
//! `FATTURAPA_MARIADB_URL`.
#![cfg(feature = "diesel")]
#![expect(
    clippy::expect_used,
    reason = "test code: the expect message names the failing step"
)]

#[path = "support/mod.rs"]
mod support;

use diesel::prelude::*;
use fatturapa::Document;

diesel::table! {
    /// One document in each column kind every backend has.
    documents (id) {
        /// The row key.
        id -> Integer,
        /// The document in a text column.
        as_text -> Text,
        /// The document in a binary column.
        as_bytes -> Binary,
        /// The document in a nullable text column.
        optional -> Nullable<Text>,
    }
}

#[cfg(feature = "diesel-postgres")]
diesel::table! {
    use diesel::sql_types::Integer;
    use fatturapa::diesel::Xml;

    /// One document in a `PostgreSQL` `xml` column.
    xml_documents (id) {
        /// The row key.
        id -> Integer,
        /// The document in an `xml` column.
        as_xml -> Xml,
    }
}

/// Stores the document of type `$document` read from `$bytes` in every
/// column of `documents` under `$id`, loads the row back and checks each
/// column equals the document stored.
macro_rules! store_and_load {
    ($connection:expr, $id:expr, $document:ty, $bytes:expr) => {{
        let document = <$document>::from_xml_slice(&$bytes).expect("the file reads");
        diesel::insert_into(documents::table)
            .values((
                documents::id.eq($id),
                documents::as_text.eq(&document),
                documents::as_bytes.eq(&document),
                documents::optional.eq(Some(&document)),
            ))
            .execute($connection)
            .expect("the document stores");
        let (as_text, as_bytes, optional): ($document, $document, Option<$document>) =
            documents::table
                .find($id)
                .select((documents::as_text, documents::as_bytes, documents::optional))
                .first($connection)
                .expect("the document loads");
        assert_eq!(as_text, document);
        assert_eq!(as_bytes, document);
        assert_eq!(optional.as_ref(), Some(&document));
    }};
}

/// Stores the document of type `$document` read from `$bytes` in the `xml`
/// column of `xml_documents` under `$id` and checks it loads back equal.
#[cfg(feature = "diesel-postgres")]
macro_rules! store_and_load_xml {
    ($connection:expr, $id:expr, $document:ty, $bytes:expr) => {{
        let document = <$document>::from_xml_slice(&$bytes).expect("the file reads");
        diesel::insert_into(xml_documents::table)
            .values((
                xml_documents::id.eq($id),
                xml_documents::as_xml.eq(&document),
            ))
            .execute($connection)
            .expect("the document stores");
        let as_xml: $document = xml_documents::table
            .find($id)
            .select(xml_documents::as_xml)
            .first($connection)
            .expect("the document loads");
        assert_eq!(as_xml, document);
    }};
}

/// Runs `$check` on one file of every document type, each under its own id.
macro_rules! every_document {
    ($check:ident, $connection:expr) => {{
        use fatturapa::generated::messaggi_fattura;
        use support::{fixture_bytes, sample_bytes};
        $check!(
            $connection,
            1,
            fatturapa::FatturaElettronica,
            sample_bytes("IT01234567890_FPA01.xml")
        );
        $check!(
            $connection,
            2,
            fatturapa::FatturaElettronicaSemplificata,
            fixture_bytes("invoices/td09-simplified-debit-note.xml")
        );
        $check!(
            $connection,
            3,
            fatturapa::AttestazioneTrasmissioneFattura,
            sample_bytes("IT01234567890_11111_AT_001.xml")
        );
        $check!(
            $connection,
            4,
            fatturapa::MetadatiInvioFile,
            sample_bytes("IT01234567890_11111_MT_001.xml")
        );
        $check!(
            $connection,
            5,
            fatturapa::NotificaDecorrenzaTermini,
            sample_bytes("IT01234567890_11111_DT_001.xml")
        );
        $check!(
            $connection,
            6,
            fatturapa::NotificaEsitoCommittente,
            sample_bytes("IT01234567890_11111_EC_001.xml")
        );
        $check!(
            $connection,
            7,
            fatturapa::NotificaEsito,
            sample_bytes("IT01234567890_11111_NE_001.xml")
        );
        $check!(
            $connection,
            8,
            fatturapa::NotificaMancataConsegna,
            sample_bytes("IT01234567890_11111_MC_001.xml")
        );
        $check!(
            $connection,
            9,
            fatturapa::NotificaScarto,
            sample_bytes("IT01234567890_11111_NS_001.xml")
        );
        $check!(
            $connection,
            10,
            fatturapa::RicevutaConsegna,
            sample_bytes("IT01234567890_11111_RC_001.xml")
        );
        $check!(
            $connection,
            11,
            fatturapa::ScartoEsitoCommittente,
            sample_bytes("IT01234567890_11111_SE_001.xml")
        );
        $check!(
            $connection,
            12,
            messaggi_fattura::FileMetadati,
            fixture_bytes("messaggi-fattura/IT01234567890_FPR01_MT_001.xml")
        );
        $check!(
            $connection,
            13,
            messaggi_fattura::RicevutaConsegna,
            fixture_bytes("messaggi-fattura/IT01234567890_FPR01_RC_001.xml")
        );
        $check!(
            $connection,
            14,
            messaggi_fattura::RicevutaScarto,
            fixture_bytes("messaggi-fattura/IT01234567890_FPR01_NS_001.xml")
        );
        $check!(
            $connection,
            15,
            messaggi_fattura::RicevutaImpossibilitaRecapito,
            fixture_bytes("messaggi-fattura/IT01234567890_FPR01_MC_001.xml")
        );
    }};
}

/// The URL in the environment variable `variable`.
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
fn database_url(variable: &str) -> String {
    std::env::var(variable)
        .unwrap_or_else(|error| panic!("{variable} names a scratch database: {error}"))
}

#[cfg(feature = "diesel-sqlite")]
#[test]
fn sqlite_stores_every_document() {
    let connection = &mut SqliteConnection::establish(":memory:").expect("SQLite opens");
    // Diesel has no DDL builder, so the table `documents` describes is created as SQL.
    diesel::sql_query(
        "CREATE TABLE documents (id INTEGER PRIMARY KEY, as_text TEXT NOT NULL, \
         as_bytes BLOB NOT NULL, optional TEXT)",
    )
    .execute(connection)
    .expect("the table is created");
    every_document!(store_and_load, connection);
}

#[cfg(feature = "diesel-sqlite")]
#[test]
fn sqlite_text_that_is_no_document_fails_to_load() {
    let connection = &mut SqliteConnection::establish(":memory:").expect("SQLite opens");
    // Diesel has no DDL builder, so the table `documents` describes is created as SQL.
    diesel::sql_query(
        "CREATE TABLE documents (id INTEGER PRIMARY KEY, as_text TEXT NOT NULL, \
         as_bytes BLOB NOT NULL, optional TEXT)",
    )
    .execute(connection)
    .expect("the table is created");
    diesel::insert_into(documents::table)
        .values((
            documents::id.eq(1),
            documents::as_text.eq("<p:FatturaElettronica"),
            documents::as_bytes.eq(b"<p:FatturaElettronica".as_slice()),
        ))
        .execute(connection)
        .expect("the text stores");
    let as_text = documents::table
        .select(documents::as_text)
        .first::<fatturapa::FatturaElettronica>(connection);
    assert!(
        matches!(as_text, Err(diesel::result::Error::DeserializationError(_))),
        "{as_text:?}"
    );
    let as_bytes = documents::table
        .select(documents::as_bytes)
        .first::<fatturapa::FatturaElettronica>(connection);
    assert!(
        matches!(
            as_bytes,
            Err(diesel::result::Error::DeserializationError(_))
        ),
        "{as_bytes:?}"
    );
}

#[cfg(feature = "diesel-postgres")]
#[test]
fn postgres_stores_every_document() {
    let connection = &mut PgConnection::establish(&database_url("FATTURAPA_POSTGRES_URL"))
        .expect("PostgreSQL connects");
    connection
        .begin_test_transaction()
        .expect("the test transaction opens");
    // Diesel has no DDL builder, so the tables `documents` and `xml_documents` describe are created as SQL.
    diesel::sql_query(
        "CREATE TEMPORARY TABLE documents (id INTEGER PRIMARY KEY, as_text TEXT NOT NULL, \
         as_bytes BYTEA NOT NULL, optional TEXT)",
    )
    .execute(connection)
    .expect("the table is created");
    diesel::sql_query(
        "CREATE TEMPORARY TABLE xml_documents (id INTEGER PRIMARY KEY, as_xml XML NOT NULL)",
    )
    .execute(connection)
    .expect("the table is created");
    every_document!(store_and_load, connection);
    every_document!(store_and_load_xml, connection);
}

#[cfg(feature = "diesel-mysql")]
#[test]
fn mysql_stores_every_document() {
    let connection = &mut MysqlConnection::establish(&database_url("FATTURAPA_MYSQL_URL"))
        .expect("MySQL connects");
    // Diesel has no DDL builder, so the table `documents` describes is created as SQL.
    diesel::sql_query(
        "CREATE TEMPORARY TABLE documents (id INTEGER PRIMARY KEY, \
         as_text LONGTEXT CHARACTER SET utf8mb4 NOT NULL, as_bytes LONGBLOB NOT NULL, \
         optional LONGTEXT CHARACTER SET utf8mb4)",
    )
    .execute(connection)
    .expect("the table is created");
    every_document!(store_and_load, connection);
}

#[cfg(feature = "diesel-mariadb")]
#[test]
fn mariadb_stores_every_document() {
    let connection = &mut MariadbConnection::establish(&database_url("FATTURAPA_MARIADB_URL"))
        .expect("MariaDB connects");
    // Diesel has no DDL builder, so the table `documents` describes is created as SQL.
    diesel::sql_query(
        "CREATE TEMPORARY TABLE documents (id INTEGER PRIMARY KEY, \
         as_text LONGTEXT CHARACTER SET utf8mb4 NOT NULL, as_bytes LONGBLOB NOT NULL, \
         optional LONGTEXT CHARACTER SET utf8mb4)",
    )
    .execute(connection)
    .expect("the table is created");
    every_document!(store_and_load, connection);
}
