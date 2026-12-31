// The words of the page's address go into the template: ?title=… into every [data-word="title"] (given empty, it is taken
// away). ?blank leaves all words out and their room there. ?film=4 has it go again after four seconds; show(1.25) holds it a
// second and a quarter in, for render.py. The address never names a file to show, or a link could put anybody's picture here:
// render.py hands its own over, putPicture("picture", "file:///…").
const asked = new URLSearchParams(location.search);
for (const place of document.querySelectorAll("[data-word]")) {
  const words = asked.get(place.dataset.word);
  if (words === "") place.remove();
  else if (words !== null) place.textContent = words;
}
// (A colour or a length, ?--left=red: nothing that would fetch a file.)
for (const [name, value] of asked) if (name.startsWith("--") && !/url|image|src|\\/i.test(value)) document.body.style.setProperty(name, value);
document.body.classList.toggle("blank", asked.has("blank"));
if (asked.get("film")) document.documentElement.style.setProperty("--film", `${asked.get("film")}s`);
globalThis.show = seconds => {
  for (const motion of document.getAnimations()) { motion.pause(); motion.currentTime = seconds * 1000; }
};
// The picture at `from` in every <img data-picture="name">, or, given empty, none there. Whether it can be shown.
globalThis.putPicture = async (name, from) => {
  const places = [...document.querySelectorAll("img[data-picture]")].filter(place => place.dataset.picture === name);
  for (const place of places) if (from) place.src = from; else place.remove();
  const shown = places.map(place => !from || place.decode().then(() => true, () => false));
  return (await Promise.all(shown)).every(Boolean);
};
globalThis.ready = Promise.all([document.fonts.ready, ...[...document.images].map(picture => picture.decode().catch(() => {}))]);
