import { copyFileSync, mkdirSync } from "node:fs";
mkdirSync("public", { recursive: true });
copyFileSync("../target/wasm32-unknown-unknown/release/gp_wasm.wasm", "public/gp.wasm");
