// Each page is a folder with an index.html, and its address ends in "/".
// Anything with a file extension is a file. A missing one of either is a 404.
// The site has one address, so "www." leads to the same page without it.
function handler(event) {
  var request = event.request;
  var uri = request.uri;
  var host = request.headers.host ? request.headers.host.value : '';
  var www = host.indexOf('www.') === 0;
  var isFolder = uri.charAt(uri.length - 1) === '/';
  var isPage = !isFolder && uri.substring(uri.lastIndexOf('/') + 1).indexOf('.') === -1;
  if (www || isPage) {
    // One "/" in front: "//example.com/" would lead to another site.
    var path = '/' + uri.replace(/^[\/\\]+/, '') + (isPage ? '/' : '');
    return {
      statusCode: 301,
      statusDescription: 'Moved Permanently',
      headers: { location: { value: (www ? 'https://' + host.substring(4) : '') + path + query(request.querystring) } },
    };
  }
  if (isFolder) request.uri = uri + 'index.html';
  return request;
}

// CloudFront gives the query in parts, encoded as they came.
function query(parameters) {
  var parts = [];
  for (var name in parameters || {}) {
    var values = parameters[name].multiValue || [parameters[name]];
    for (var i = 0; i < values.length; i++) parts.push(name + (values[i].value ? '=' + values[i].value : ''));
  }
  return parts.length ? '?' + parts.join('&') : '';
}
