// The words of the page's address go into the template: ?title=… into every [data-word="title"] (given empty, it is taken
// away), ?picture=… into every [data-picture="picture"], likewise. ?blank leaves all words out and their room there. ?film=4
// has it go again after four seconds; show(1.25) holds it a second and a quarter in, for render.py.
const asked = new URLSearchParams(location.search);
for (const place of document.querySelectorAll("[data-word]")) {
  const words = asked.get(place.dataset.word);
  if (words === "") place.remove();
  else if (words !== null) place.textContent = words;
}
for (const place of document.querySelectorAll("[data-picture]")) {
  const picture = asked.get(place.dataset.picture);
  if (picture === "") place.remove();
  else if (picture) place.src = picture;
}
for (const [name, value] of asked) if (name.startsWith("--")) document.body.style.setProperty(name, value);
document.body.classList.toggle("blank", asked.has("blank"));
if (asked.get("film")) document.documentElement.style.setProperty("--film", `${asked.get("film")}s`);
globalThis.show = seconds => {
  for (const motion of document.getAnimations()) { motion.pause(); motion.currentTime = seconds * 1000; }
};
globalThis.ready = Promise.all([document.fonts.ready, ...[...document.images].map(picture => picture.decode().catch(() => {}))]);
