import { files } from '../../release.json'

export const getStaticPaths = () => files.filter((file) => file.signature).map((file) => ({ params: { name: file.name }, props: file }))
export const GET = ({ props }) => new Response(props.signature)
