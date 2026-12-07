// The chat model's name as the interface writes it.
//
// One constant, so the next model change is this line and `glm.rs`, not a
// search through every screen. `tests/modelName.test.js` ties it to
// `glm::DEFAULT_MODEL`, and checks the two places that cannot import it, the
// window title in `index.html` and `tauri.conf.json`.
export const MODEL_NAME = "GLM-5.3";
