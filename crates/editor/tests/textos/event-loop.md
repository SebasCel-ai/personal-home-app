JavaScript hace ==una sola cosa a la vez==. El event loop es quien decide qué sigue cuando esa cosa termina.

## Cómo decide

1. Vacía la pila: corre todo lo que ya empezó.
2. Atiende **todas** las microtareas, como las promesas.
3. Toma *una* tarea, como un `setTimeout`, y vuelve a empezar.

## Ejemplo

```js
console.log('uno')
setTimeout(() => console.log('cuatro'), 0)
Promise.resolve().then(() => console.log('tres'))
console.log('dos') // esto va antes que las promesas
```

> Un `setTimeout` de 0 no corre ya: corre cuando le toca.

## Qué va en cada cola

| Cola | Quién entra | Cuándo |
| --- | --- | --- |
| Microtareas | Promesas | Antes de seguir |
| Tareas | `setTimeout`, clics | Una por vuelta |

## Me falta

- [x] Entender las promesas
- [ ] Probar qué pasa si una microtarea crea otra
- [ ] Ver cómo cambia en Node