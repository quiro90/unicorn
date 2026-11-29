class ChatClient {
  Future<void> startSharing(String id) async {
    await _http.chatPost('/locations/start', {'id': id});
  }
}
