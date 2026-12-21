# Parches

## i-slint-backend-android-activity

Copia de `i-slint-backend-android-activity` 1.19.1 (de Slint, misma licencia: ver `LICENSES`).
El único cambio está en `java/SlintAndroidJavaHelper.java`, en `SlintInputView`, marcado con
"Warrior Cats Sheet Maker".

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

Al actualizar Slint hay que volver a copiar la versión nueva y repetir el cambio, o quitar el
parche si Slint ya lo corrigió.
