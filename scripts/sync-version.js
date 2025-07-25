#!/usr/bin/env node

/**
 * Version synchronization script for Prescription
 * Ensures package.json, Cargo.toml, and tauri.conf.json have consistent versions
 */

import { readFileSync, writeFileSync } from 'fs';
import { join } from 'path';

const ROOT_DIR = process.cwd();
const PACKAGE_JSON_PATH = join(ROOT_DIR, 'package.json');
const CARGO_TOML_PATH = join(ROOT_DIR, 'src-tauri', 'Cargo.toml');
const TAURI_CONF_PATH = join(ROOT_DIR, 'src-tauri', 'tauri.conf.json');

function readJson(filePath) {
  return JSON.parse(readFileSync(filePath, 'utf8'));
}

function writeJson(filePath, data) {
  writeFileSync(filePath, JSON.stringify(data, null, 2) + '\n');
}

function updateCargoToml(filePath, newVersion) {
  const content = readFileSync(filePath, 'utf8');
  const updatedContent = content.replace(
    /^version = ".*"$/m,
    `version = "${newVersion}"`
  );
  writeFileSync(filePath, updatedContent);
}

function main() {
  try {
    // Read current version from package.json (source of truth)
    const packageJson = readJson(PACKAGE_JSON_PATH);
    const version = packageJson.version;
    
    console.log(`Syncing version to ${version}...`);
    
    // Update Cargo.toml
    updateCargoToml(CARGO_TOML_PATH, version);
    console.log(`✓ Updated ${CARGO_TOML_PATH}`);
    
    // Update tauri.conf.json
    const tauriConf = readJson(TAURI_CONF_PATH);
    tauriConf.version = version;
    writeJson(TAURI_CONF_PATH, tauriConf);
    console.log(`✓ Updated ${TAURI_CONF_PATH}`);
    
    console.log(`✅ All versions synced to ${version}`);
    
  } catch (error) {
    console.error('❌ Version sync failed:', error.message);
    process.exit(1);
  }
}

main();