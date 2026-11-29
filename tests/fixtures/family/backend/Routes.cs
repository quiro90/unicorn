namespace Chat
{
    internal static class Routes
    {
        public static void Map(RouteGroupBuilder group)
        {
            group.MapCommand<StartRequest, StartResponse, StartLocationShareService>("/locations/start");
            group.MapCommand<StopRequest, StopResponse, StopLocationShareService>("/locations/stop");
        }
    }
}
