# Sketch

One draws a secret word, and the others guess. Two or more can play.

1. Everyone presses **Join the game**.
2. Whoever's turn it is presses **I'm ready**, picks one of three words and draws.
3. The others type guesses. When one is right, the one who draws presses **Yes!**,
   or just keeps drawing: the next stroke gives the points too.
4. The first right guess gets 3 points, and the drawing gets 2. Then it's the turn
   of whoever has waited longest.

If someone has gone, press **… isn't here** and the game goes on without them.
The words are in `words.ts`, and the points are at the top of `app.tsx`.
