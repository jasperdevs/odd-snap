import { Link } from "react-router";

export default function NotFound() {
  return (
    <div className="flex flex-col items-center py-32 text-center">
      <h1 className="font-pixel text-[72px] leading-none">404</h1>
      <p className="mt-3 mb-8 text-[18px] text-[#0D0D0D]/75">there is nothing here.</p>
      <Link to="/" className="pixel-btn bg-white">back to home</Link>
    </div>
  );
}
