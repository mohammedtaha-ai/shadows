// The installed product is Shadows; NYLRA names only the companion character.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';

const read=(file:string)=>readFile(new URL('../'+file,import.meta.url),'utf8');

test('the desktop app is named Shadows in every manifest',async()=>{
 const tauri=JSON.parse(await read('src-tauri/tauri.conf.json'));
 assert.equal(tauri.productName,'Shadows');
 assert.equal(tauri.identifier,'app.shadows.desktop');
 assert.equal(JSON.parse(await read('package.json')).name,'shadows-desktop');
 assert.match(await read('src-tauri/Cargo.toml'),/^\[package\]\r?\nname = "shadows-desktop"$/m);
});
