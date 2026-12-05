//! The catalog: metadata stored like data. Stage 6 adds indexes, stage 12 adds statistics.

use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::optimizer::stats::TableStats;
use crate::storage::page::PageId;
use crate::types::Schema;

// @stage 03
/// The identity of a table in the catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TableId(pub u32);

// @stage 03
impl TableId {
    /// Build a table id.
    pub fn new(value: u32) -> Self {
        // @stage 03 solution begin
        TableId(value)
        // @stage 03 solution end
    }

    /// The id as a number.
    pub fn value(self) -> u32 {
        // @stage 03 solution begin
        self.0
        // @stage 03 solution end
    }
}

// @stage 06
/// One index over one table column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexInfo {
    /// The index name in the catalog.
    pub name: String,
    /// The table it belongs to.
    pub table: TableId,
    /// The column position it indexes.
    pub column: usize,
    /// The index's root page.
    pub root_page: PageId,
}

// @stage 06
impl IndexInfo {
    /// Build an index description.
    pub fn new(name: &str, table: TableId, column: usize, root_page: PageId) -> Self {
        // @stage 06 solution begin
        IndexInfo {
            name: name.to_string(),
            table,
            column,
            root_page,
        }
        // @stage 06 solution end
    }
}

// @stage 03
/// A table's metadata: id, name, schema and first heap page.
#[derive(Clone, Debug)]
pub struct TableInfo {
    id: TableId,
    name: String,
    schema: Schema,
    root_page: PageId,
    indexes: Vec<IndexInfo>,
    stats: Option<TableStats>,
}

// @stage 03
impl TableInfo {
    /// Build the metadata for a table.
    pub fn new(id: TableId, name: &str, schema: Schema, root_page: PageId) -> Self {
        // @stage 03 solution begin
        TableInfo {
            id,
            name: name.to_string(),
            schema,
            root_page,
            indexes: Vec::new(),
            stats: None,
        }
        // @stage 03 solution end
    }

    /// The table id.
    pub fn id(&self) -> TableId {
        // @stage 03 solution begin
        self.id
        // @stage 03 solution end
    }

    /// The table name.
    pub fn name(&self) -> &str {
        // @stage 03 solution begin
        &self.name
        // @stage 03 solution end
    }

    /// The table's schema.
    pub fn schema(&self) -> &Schema {
        // @stage 03 solution begin
        &self.schema
        // @stage 03 solution end
    }

    /// The first page of the table's heap.
    pub fn root_page(&self) -> PageId {
        // @stage 03 solution begin
        self.root_page
        // @stage 03 solution end
    }

    // @stage 06
    /// The indexes defined on the table.
    pub fn indexes(&self) -> &[IndexInfo] {
        // @stage 06 solution begin
        &self.indexes
        // @stage 06 solution end
    }

    // @stage 12
    /// The last statistics built by `ANALYZE`, if any.
    pub fn stats(&self) -> Option<&TableStats> {
        // @stage 12 solution begin
            todo!("stage 12: build table statistics and equi-depth histograms")
        // @stage 12 solution end
    }
}

// @stage 03
/// The catalog: a name-to-table map plus the metadata of each table.
pub struct Catalog {
    tables: BTreeMap<TableId, TableInfo>,
    by_name: BTreeMap<String, TableId>,
    next_id: TableId,
}

// @stage 03
impl Catalog {
    /// An empty catalog.
    pub fn new() -> Self {
        // @stage 03 solution begin
        Catalog {
            tables: BTreeMap::new(),
            by_name: BTreeMap::new(),
            next_id: TableId(0),
        }
        // @stage 03 solution end
    }

    /// Register a table and return its id.
    pub fn create_table(
        &mut self,
        name: &str,
        schema: Schema,
        root_page: PageId,
    ) -> Result<TableId> {
        // @stage 03 solution begin
        if self.by_name.contains_key(name) {
            return Err(Error::Invalid(format!("table {name:?} already exists")));
        }
        let id = self.next_id;
        let next = self.next_id.0.checked_add(1).ok_or(Error::Full)?;
        self.next_id = TableId(next);
        self.tables
.insert(id, TableInfo::new(id, name, schema, root_page));
        self.by_name.insert(name.to_string(), id);
        Ok(id)
        // @stage 03 solution end
    }

    /// Look a table up by name.
    pub fn table(&self, name: &str) -> Option<&TableInfo> {
        // @stage 03 solution begin
        self.by_name.get(name).and_then(|id| self.tables.get(id))
        // @stage 03 solution end
    }

    /// Look a table up by id.
    pub fn table_by_id(&self, id: TableId) -> Option<&TableInfo> {
        // @stage 03 solution begin
        self.tables.get(&id)
        // @stage 03 solution end
    }

    /// Every table, in id order.
    pub fn tables(&self) -> Vec<&TableInfo> {
        // @stage 03 solution begin
        self.tables.values().collect()
        // @stage 03 solution end
    }

    /// Point a table's heap at a new first page.
    pub fn set_root_page(&mut self, table: TableId, root_page: PageId) -> Result<()> {
        // @stage 03 solution begin
        let info = self.tables.get_mut(&table).ok_or(Error::NotFound)?;
        info.root_page = root_page;
        Ok(())
        // @stage 03 solution end
    }

    // @stage 06
    /// Register an index over a table column.
    pub fn create_index(
        &mut self,
        table: TableId,
        name: &str,
        column: usize,
        root_page: PageId,
    ) -> Result<()> {
        // @stage 06 solution begin
        let info = self.tables.get_mut(&table).ok_or(Error::NotFound)?;
        if column >= info.schema.len() {
            return Err(Error::Invalid(format!(
                "column {column} is outside the schema of table {:?}",
                info.name
            )));
        }
        if info.indexes.iter().any(|index| index.name == name) {
            return Err(Error::Invalid(format!(
                "table {:?} already has an index named {name:?}",
                info.name
            )));
        }
        info.indexes
.push(IndexInfo::new(name, table, column, root_page));
        Ok(())
        // @stage 06 solution end
    }

    // @stage 06
    /// Look an index up by table and name.
    pub fn index(&self, table: TableId, name: &str) -> Option<&IndexInfo> {
        // @stage 06 solution begin
        self.tables
.get(&table)?
.indexes
.iter()
.find(|index| index.name == name)
        // @stage 06 solution end
    }

    // @stage 12
    /// Store freshly built statistics for a table.
    pub fn set_stats(&mut self, table: TableId, stats: TableStats) -> Result<()> {
        // @stage 12 solution begin
            todo!("stage 12: build table statistics and equi-depth histograms")
        // @stage 12 solution end
    }
}

// @stage 03
impl Default for Catalog {
    fn default() -> Self {
        // @stage 03 solution begin
        Catalog::new()
        // @stage 03 solution end
    }
}
