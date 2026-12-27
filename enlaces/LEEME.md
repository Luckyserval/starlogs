# Enlaces de personajes

Programa pequeño para [Cloudflare Workers](https://developers.cloudflare.com/workers/). Guarda los personajes que se
comparten con **Compartir con un enlace** y los entrega a la app y a la página de `web/index.html`.

- Cada uno dura 3 días y Cloudflare lo borra solo. El máximo es de 24 MB por personaje.
- El código del enlace es al azar: sin él no se puede llegar al personaje. No guarda quién lo subió.
- Limita los envíos seguidos.

## Publicarlo

Desde esta carpeta, con Node.js instalado:

```
npx wrangler login
npx wrangler kv namespace create PERSONAJES
npx wrangler deploy
```

El segundo comando muestra el `id` que va en `wrangler.toml`. La dirección que muestra `deploy` va en `SERVICIO`, en
`src/enlaces.rs`, y en `web/index.html`.

Para probarlo aquí: `npx wrangler dev`.
