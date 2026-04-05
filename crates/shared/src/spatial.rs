use bevy::prelude::*;
use std::collections::HashMap;
use crate::config::CHUNK_SIZE;

#[derive(Resource, Debug)]
pub struct SpatialHashGrid {
    pub cell_size: u16,
    pub cells: HashMap<(u8, u8), Vec<Entity>>,
}

impl Default for SpatialHashGrid {
    fn default() -> Self {
        Self {
            cell_size: CHUNK_SIZE,
            cells: HashMap::new(),
        }
    }
}

impl SpatialHashGrid {
    pub fn clear(&mut self) {
        self.cells.clear();
    }

    pub fn insert(&mut self, chunk: (u8, u8), entity: Entity) {
        self.cells.entry(chunk).or_default().push(entity);
    }

    pub fn query_cell(&self, chunk: (u8, u8)) -> &[Entity] {
        self.cells.get(&chunk).map(|v| v.as_slice()).unwrap_or(&[])
    }

    pub fn query_aoi(&self, center: (u8, u8)) -> Vec<Entity> {
        let mut result = Vec::new();
        for dy in -1i8..=1 {
            for dx in -1i8..=1 {
                let cx = center.0 as i8 + dx;
                let cy = center.1 as i8 + dy;
                if cx >= 0 && cy >= 0 {
                    let chunk = (cx as u8, cy as u8);
                    result.extend_from_slice(self.query_cell(chunk));
                }
            }
        }
        result
    }

    pub fn rebuild(&mut self, positions: impl Iterator<Item = (Entity, (u8, u8))>) {
        self.clear();
        for (entity, chunk) in positions {
            self.insert(chunk, entity);
        }
    }
}
