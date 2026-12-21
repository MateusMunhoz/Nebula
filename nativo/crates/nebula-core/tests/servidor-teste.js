'use strict';
// Abre o servidor do modo Internet de verdade, para o teste em Rust criar uma sala nele
const path = require('path');
const { createInternetServer } = require(path.resolve(__dirname, '../../../../servidor-internet/server'));

const servidor = createInternetServer({ port: Number(process.argv[2]), host: '127.0.0.1', denyDelayMs: 0 });
servidor.listen().then(() => console.log('pronto'));
setTimeout(() => process.exit(1), 120000);
