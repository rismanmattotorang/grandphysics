// Adds the player and the paper to the built site.
import { cpSync } from "node:fs";

const at = (path) => new URL(path, import.meta.url);
cpSync(at("../web/dist/"), at("dist/play/"), { recursive: true });
cpSync(at("../paper/main.pdf"), at("dist/grandphysics.pdf"));
