pub fn copy_table_chunk(table_start: usize, table: &mut [u8], chunk_start: usize, chunk: &[u8]) {
    let from = table_start.max(chunk_start);
    let to = (table_start + table.len()).min(chunk_start + chunk.len());
    if from < to {
        table[from - table_start..to - table_start]
            .copy_from_slice(&chunk[from - chunk_start..to - chunk_start]);
    }
}
