import { Link } from "react-router";
import { PageHeader } from "../components/Page";

export default function NotFound() {
  return (
    <div>
      <PageHeader title="404">there is nothing here.</PageHeader>
      <Link to="/" className="pixel-btn my-12 bg-white">back to home</Link>
    </div>
  );
}
