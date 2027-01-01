/** The website's camp, for screens without a list. It fills the nearest .camp. */
export default function Camp({ asleep = false }: { asleep?: boolean }) {
  return (
    <div className="scene" aria-hidden="true">
      <img src="/art/camp-dark.webp" alt="" /><img className="lit" src="/art/camp-lit.webp" alt="" />
      <i className="fire" /><i className={`goat ${asleep ? "goat-sleep" : ""}`} />
    </div>
  );
}
