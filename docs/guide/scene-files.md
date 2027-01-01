# Write a scene

A scene is one JSON file. It states variables, how fast they change, what to draw and what must stay constant. It cannot run code, read files or open connections, so a scene from a stranger is safe to open.

## A mass on a spring

```json
{
  "schema": "grandphysics.scene/1",
  "id": "spring", "title": "Mass on a spring", "domain": "mechanics",
  "idea": "Energy moves between spring and mass, and its total does not change.",
  "duration": 12,
  "params": [
    { "id": "k", "symbol": "k", "label": "Stiffness", "unit": "N/m", "min": 1, "max": 20, "step": 0.5, "default": 4 }
  ],
  "state": [
    { "id": "x", "init": "1", "rate": "v" },
    { "id": "v", "init": "0", "rate": "0 - k*x" }
  ],
  "view": [-2, -1, 2, 1],
  "shapes": [
    { "shape": "spring", "from": ["-2", "0"], "to": ["x", "0"], "ink": "muted" },
    { "shape": "disc", "at": ["x", "0"], "r": 14, "ink": "primary" }
  ],
  "readouts": [{ "id": "position", "value": "x", "unit": "m" }],
  "conserved": [{ "law": "Energy is conserved", "value": "v^2 + k*x^2", "tolerance": 1e-6 }]
}
```

Save it as `spring.gpscene.json` and watch it:

```sh
gp serve spring.gpscene.json      # in the browser, reloads when you save
gp check spring.gpscene.json      # laws and citations
```

## Add a question

`challenge` names two settings, a reading and a few ranges. You do not mark the right option. The simulator runs both settings, and the scene is refused unless the result falls in exactly one range. The [spring pendulum](../../examples/spring-pendulum.gpscene.json) has one.

## Cite a theorem

```sh
gp search harmonic oscillator energy
```

Put the full name under `lean` with the role `defines` for a definition you draw or `checks` for a theorem your law states. `gp check` refuses a name that does not exist.

The [specification](../../SPECS.md#6-scene-files) lists every field, function and limit.
