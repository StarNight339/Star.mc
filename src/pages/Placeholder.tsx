import { Tilt } from "../components/Tilt";

export function Placeholder({ title, note }: { title: string; note: string }) {
  return (
    <div className="p-8">
      <h1 className="text-2xl font-bold">{title}</h1>
      <Tilt max={6} className="glass mt-5 max-w-md rounded-2xl p-6">
        <p className="text-muted">{note}</p>
      </Tilt>
    </div>
  );
}
