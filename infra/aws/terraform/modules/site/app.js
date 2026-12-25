// Addresses such as /routes/1 are pages of the app, so they get index.html.
// Anything with a file extension is a file, and is a 404 when missing.
function handler(event) {
  var request = event.request;
  var name = request.uri.substring(request.uri.lastIndexOf('/') + 1);
  if (name.indexOf('.') === -1) {
    request.uri = '/index.html';
  }
  return request;
}
