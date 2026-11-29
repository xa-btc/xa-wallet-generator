import {fileURLToPath} from 'node:url';
import {mkdirSync} from 'node:fs';
import {partitionArchive} from './server/archive-maintenance.js';
const directory=fileURLToPath(new URL('../saved/',import.meta.url));
mkdirSync(directory,{recursive:true});
const result=await partitionArchive(directory,{log:console.log});
console.log(JSON.stringify(result,null,2));
