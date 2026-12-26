# Parches

## i-slint-backend-android-activity

Copia de `i-slint-backend-android-activity` 1.19.1 (de Slint, misma licencia: ver `LICENSES`).
El único cambio está en `java/SlintAndroidJavaHelper.java`, en `SlintInputView`, marcado con
"Starlogs".

Problema: Slint contesta al teclado de Android de forma asíncrona. Si la app tarda un momento
(por ejemplo, al redibujar una ficha larga) y la persona sigue escribiendo, Slint le devuelve
un texto más viejo que el del editor. El original lo reemplazaba entero, se perdía la marca de
la palabra en curso y el teclado volvía a insertar la palabra completa con cada letra
("aguuu" quedaba "aagaguaguuaguuu").

Arreglo: el editor recuerda los textos que mandó a Slint y descarta las respuestas que ya
quedaron viejas. Los cambios que hace la propia app (abrir otro personaje, etc.) se aplican igual.

Segundo arreglo, para el teclado de Samsung (el de Google no lo necesita): el teclado de
Samsung lleva su propia copia del texto y la sigue con `getExtractedText` (pidiendo avisos) y con
`updateSelection` después de cada cambio, como hace `TextView`. El original no avisaba ninguna de
las dos cosas y, al reemplazar el texto, perdía la marca de la palabra en curso. Ahora el editor
contesta `getExtractedText`, avisa al teclado tras cada cambio y vuelve a marcar la palabra que
Slint sigue componiendo.

## i-slint-core

Copia de `i-slint-core` 1.19.1 (de Slint, misma licencia: ver `LICENSES`). Los cambios están
en `items/flickable.rs`, `items/text.rs`, `item_tree.rs` y `window.rs`, marcados con "Starlogs".

Problema: con una zona deslizable dentro de otra (un recuadro de texto dentro de la página), al
arrastrar con el dedo Slint siempre movía la de fuera, y el texto del recuadro no se podía recorrer.

Arreglo: la de fuera deja pasar el gesto mientras la de dentro, bajo el dedo, todavía pueda moverse
en esa dirección. Al llegar al tope sigue la de fuera.

Segundo arreglo: la gota del cursor se esconde cuando el cursor queda fuera de lo que se ve, en vez
de flotar sobre el resto de la app.

Tercer arreglo, para los textos largos en el celular:

- Al deslizar despacio sobre un texto, Slint movía el cursor en vez de la página. Ahora el dedo
  siempre desliza, y el cursor se mueve al levantarlo si no hubo deslizamiento, como en Android. Si
  una pulsación larga ya está seleccionando, el dedo extiende la selección.
- Cuando el recuadro llega a su tope, la página sigue desde ahí, sin saltar todo lo recorrido.
- Slint descontaba el teclado del alto de cada zona deslizable, y la app ya se achica sola: contado
  dos veces, el texto se pasaba de su final y el cursor quedaba fuera de la vista.
- El renglón del cursor queda a la vista al abrirse el teclado y al pegar.

## softbuffer

Copia de `softbuffer` 0.4.8 (licencia MIT o Apache 2.0: ver `LICENSE-MIT` y `LICENSE-APACHE`). El
cambio está en `src/backends/win32.rs`, marcado con "Starlogs".

Problema: en Windows, en algunas aperturas quedaba una línea blanca al pie de la ventana, que no se
iba ni al cambiarla de tamaño. El original pide el DC de la ventana una sola vez, al crearla.

Arreglo: se pide uno nuevo cada vez que se copia el dibujo a la ventana.

## Al actualizar Slint

Hay que volver a copiar la versión nueva y repetir los cambios, o quitar
cada parche si Slint ya lo corrigió.
