// Each page is a folder with an index.html, and its address ends in "/".
// Anything with a file extension is a file. A missing one of either is a 404.
function handler(event) {
  var request = event.request;
  var uri = request.uri;
  if (uri.charAt(uri.length - 1) === '/') {
    request.uri = uri + 'index.html';
  } else if (uri.substring(uri.lastIndexOf('/') + 1).indexOf('.') === -1) {
    // One "/" in front: "//example.com/" would lead to another site.
    return {
      statusCode: 301,
      statusDescription: 'Moved Permanently',
      headers: { location: { value: '/' + uri.replace(/^[\/\\]+/, '') + '/' } },
    };
  }
  return request;
}
