import {cp,mkdir,rm} from 'node:fs/promises';
await mkdir('public/vendor',{recursive:true});
await rm('public/vendor/core',{recursive:true,force:true});
await cp('node_modules/@ffmpeg/ffmpeg/dist/esm','public/vendor/ffmpeg',{recursive:true});
await mkdir('public/vendor/core',{recursive:true});
await cp('node_modules/@ffmpeg/core/dist/esm/ffmpeg-core.js','public/vendor/core/ffmpeg-core.js');
