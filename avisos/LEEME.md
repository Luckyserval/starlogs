# Errores y sugerencias

Programa pequeño para [Cloudflare Workers](https://developers.cloudflare.com/workers/). Recibe lo que se
manda desde **Configuración → Errores y sugerencias** y lo pasa a Discord: los errores a un canal y las sugerencias a otro.

- Las direcciones de los canales son secretos (`WEBHOOK_ERRORES` y `WEBHOOK_SUGERENCIAS`) que solo están en
  Cloudflare: nunca en el código ni en la app.
- Acepta texto y hasta 3 capturas (PNG o JPEG, 9 MB en total), limita los envíos seguidos y no guarda los mensajes.

## Publicarlo

Desde esta carpeta, con Node.js instalado:

```
npx wrangler login
npx wrangler deploy
npx wrangler secret put WEBHOOK_ERRORES
npx wrangler secret put WEBHOOK_SUGERENCIAS
```

Los dos últimos piden la dirección del webhook de cada canal. La dirección que muestra `deploy` va en
`INTERMEDIARIO`, en `src/avisos.rs`.

Para probarlo aquí: las dos direcciones en `.dev.vars`, `npx wrangler dev`, y compilar la app con
`STARLOGS_AVISOS=http://127.0.0.1:8787/`.
