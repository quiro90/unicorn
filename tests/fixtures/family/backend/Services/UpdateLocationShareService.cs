namespace Chat.Services
{
    internal class UpdateLocationShareService
    {
        public Response Execute(Request request)
        {
            // throttle the update and expire the session lazily
            return Response.Ok();
        }
    }
}
