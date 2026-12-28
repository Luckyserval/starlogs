<div align="center">

**¿Qué idioma prefieres? · Which language do you prefer?**

<a href="README.md"><img src="docs/idioma-es.svg" alt="Español" height="40"></a>&nbsp;&nbsp;<a href="README.en.md"><img src="docs/idioma-en.svg" alt="English" height="40"></a>

</div>

# Starlogs - tu bitácora de rol

La app que te acompaña en el rol de *Warrior Cats*, para Windows y Android. Crea las fichas de tus gatos
(estadísticas, habilidades, gustos, personalidad, apariencia e historia), arma su árbol genealógico, anota sus sucesos en una
línea temporal y compártelos como imagen, PDF, texto para Discord o con un enlace.

![Starlogs - tu bitácora de rol](docs/portada.png)

## Descargar

### 👉 [Ir a la página de descarga](https://github.com/Luckyserval/starlogs/releases/latest)

1. Entra en el enlace de arriba.
2. En **Assets**, haz clic en **Starlogs.exe** o **Starlogs.apk** (Si estas en android) y se descarga.
3. Ábrelo y listo: no hace falta instalar nada, ni Rust ni ningún otro programa.

¿Prefieres bajarlo sin pasos? [⬇ Descarga directa del .exe](https://github.com/Luckyserval/starlogs/releases/latest/download/Starlogs.exe)

Funciona en Windows 10 y 11 de 64 bits. Como el programa no está firmado, Windows puede mostrar
«Windows protegió su PC»; para abrirlo igual, elige **Más información → Ejecutar de todas formas**.

### Android

1. Desde el celular, abre la [página de descarga](https://github.com/Luckyserval/starlogs/releases/latest)
   y toca **Starlogs.apk** ([descarga directa](https://github.com/Luckyserval/starlogs/releases/latest/download/Starlogs.apk)).
2. Abre el archivo descargado. Android pide permitir instalar apps desde el navegador: actívalo y vuelve atrás.
3. Toca **Instalar**.

Funciona en Android 10 o más nuevo, en celulares de 64 bits (casi todos los actuales).

### Actualizaciones

La app busca versiones nuevas en esta página. En Windows pregunta y se actualiza sola; en Android baja la
versión nueva al abrirse y Android pide confirmar la instalación. Los personajes se conservan.

## Qué hace

- **Personajes** guarda a todos tus personajes solo, mientras escribes. «Exportar personaje» crea un archivo `.warriors`
  con todo adentro, incluidas las imágenes, para compartir o respaldar.
- **Exportar todos** guarda todos los personajes y stickers en un solo archivo `.starlogs`. «Importar personaje» los
  recupera si reinstalas la app o cambias de dispositivo, sin tocar los que ya tengas.
- **Compartir enlace** sube el personaje y copia un enlace que dura 3 días; después la copia se borra sola.
  Al tocarlo se abre una página con el nombre y el retrato, y su botón abre la app para importarlo como personaje nuevo.
  Si tocarlo no abre la app, «Abrir un enlace copiado» lo importa desde el portapapeles. Cualquiera que tenga el enlace puede verlo mientras dura.
- **Estadísticas** se suben y bajan con − y +; «Editar» permite arrastrarlas para ordenarlas o borrarlas. Abajo, un gráfico radial
  muestra cada estadística con su nota en los colores del clan: S con todas las estrellas, y una letra menos por cada una que falta.
  Cada una va de 0 a 10 estrellas, según el máximo que elijas, y «Exportar estadísticas» guarda una imagen sólo con ellas.
- **Servidores** guarda bases con las reglas de tu servidor: estrellas, puntos, límite de habilidades, y mínimos y máximos
  según el clan. Se crean en Personajes, en «Añadir servidor», y un candado en la ficha las bloquea o desbloquea.
  También puedes escribir una habilidad para cada clan, que sus gatos reciben ya puesta. «Exportar reglas del servidor» te da un
  enlace para tu grupo, que no vence, y cada uno lo pega en «Importar reglas de servidor». También se pueden guardar en un archivo.
- **Enfermedades**, en Apariencia, guarda las de tu personaje con su nombre y la explicación de sus síntomas.
- **Gustos y personalidad** reúne los gustos, los disgustos y un recuadro opcional para describir el carácter de tu personaje,
  que aparece en la ficha solo si escribes algo. Los recuadros de texto se deslizan, así que puedes escribir todo lo que quieras.
- **Inicio** muestra tu último gato, en qué pestaña lo dejaste y tus personajes recientes. Si prefieres un menú simple,
  se cambia en Configuración.
- **Charactermancer** te guía para crear un personaje paso a paso.
- **Árbol genealógico** une a la familia de tu personaje en un lienzo sin bordes: agrega gatos nuevos o trae a los que ya
  tienes guardados, muévelos a tu gusto y descarga el árbol como imagen.
  En Windows, Suprimir quita al gato elegido y Ctrl+Z lo devuelve.
- **Línea temporal** ordena los sucesos de su vida; toca uno para contar con detalle lo que pasó.
- **Importar sticker** agrega imágenes a la ficha y las recuerda en «Mis stickers».
- **Estilo** cambia el banner (un paisaje por afiliación o una imagen propia, que puedes recortar y ajustar), las tipografías,
  el papel claro u oscuro y los colores de la ficha con una rueda de color; «Volver todos a los del clan» deshace los cambios.
- **Español o inglés**: la primera vez que abres la app, una bienvenida te deja elegir el idioma.
- **Configuración** cambia el idioma, el color de la app (Starlogs, Bosque, Océano, Arena,
  Ciruela, Medianoche, Pizarra, Navidad o Año nuevo), cada uno con su dibujo de fondo, el acabado de la ventana (mate, cristal, neutro o contraste alto), el modo claro u oscuro,
  si la app busca versiones nuevas sola, y tiene un apartado de **Contacto** con mi usuario de Discord y el servidor.
- **Errores y sugerencias**: desde Configuración puedes contarme qué falló o qué te gustaría, con hasta 3 capturas.
  Me llega directamente, sin salir de la app ni crear cuentas. Tus personajes no se envían.
- **Novedades**: al actualizar, una ventana te cuenta qué cambió. Después las encuentras en Configuración,
  en **Notas de parche**.
- **Imagen PNG** y **PDF** exportan la ficha sin la historia. El PNG siempre pesa menos de 19 MB.
- **Copiar imagen** la deja lista para pegar en Discord con Ctrl+V. En Android, **Compartir imagen** la envía a Discord
  u otra app, y lo guardado queda en Descargas/Starlogs.
- **Texto Discord** copia la ficha con formato, en mensajes de hasta 2000 caracteres.
- **Historia** se divide sola en partes de hasta 2000 caracteres, cada una con su botón.
- En Windows los datos se guardan en `%APPDATA%\Starlogs`. Borrar un personaje o una estadística pide confirmación: el borrado es permanente.

Atajos: Ctrl+N nuevo, Ctrl+O importar personaje, Ctrl+S guardar ya, Ctrl+E exportar PNG, Ctrl+V pegar un sticker
(con la ficha tocada), Supr borrar la imagen seleccionada.

## Ficha de ejemplo

![Ficha de ejemplo](docs/ficha.png)

## Banners

Cada afiliación tiene su paisaje, incluidos el Solitario y el Proscrito, y también se puede usar una imagen propia.

![Banners de cada clan](docs/banners.png)

## Compilar (solo para programadores)

Para usar la app no hace falta nada de esto. Para compilarla desde el código hace falta [Rust](https://rustup.rs). En Windows, `compilar.ps1` compila con el toolchain GNU sin Visual Studio
y deja `Starlogs.exe` en la carpeta de arriba:

`powershell -ExecutionPolicy Bypass -File compilar.ps1`

Con otro toolchain alcanza con `cargo build --release`.

`compilar-android.ps1` arma y firma `Starlogs.apk`. Necesita Java 17, el kit de Android
(plataforma 36, build-tools 36 y NDK 30) y `rustup target add aarch64-linux-android`. La clave de firma se crea
fuera del repositorio la primera vez.

| Archivo | Contenido |
|---|---|
| `ui/app.slint` | Interfaz |
| `src/lib.rs` | Estado y acciones |
| `src/plataforma/` | Lo propio de Windows y de Android (archivos, portapapeles, compartir) |
| `src/actualizar.rs` | Buscar e instalar versiones nuevas |
| `src/enlaces.rs`, `web/` | Enlaces para compartir personajes y la página que los abre |
| `src/idioma.rs`, `traducciones/` | Textos en inglés (un archivo `.po` para la interfaz y el código) |
| `parches/` | Copia de una parte de Slint con un arreglo para el teclado de Android (ver `parches/LEEME.md`) |
| `android/` | Manifiesto, código Java e icono de la app de Android |
| `src/dibujo.rs` | Dibujo de la ficha |
| `src/dibujo/escena.rs` | Paisajes de los banners |
| `src/texto.rs` | Tipografías, cortes de línea y emojis |
| `src/exportar.rs` | PNG, PDF y texto de Discord |
| `src/tema.rs` | Colores, emblemas, rangos y razas |
| `src/modelo.rs` | Datos y archivo `.warriors` |
| `src/almacen.rs` | Personajes, stickers y ajustes guardados |
| `src/ventana.rs` | Temas de la ventana |

Interfaz hecha con [Slint](https://slint.dev). Tipografías con licencia SIL OFL (`assets/fonts/licencias`).
Proyecto de fans, sin relación oficial con Erin Hunter ni con sus editoriales.
