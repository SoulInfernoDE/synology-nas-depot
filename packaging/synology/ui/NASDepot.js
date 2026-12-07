// Opens the app of Smart NAS Depot in a window of DSM. The app itself is a page
// of its own in a frame, so that DSM's styles and ours do not meet.
Ext.namespace("SYNO.SDS.NASDepot");

Ext.define("SYNO.SDS.NASDepot.Application", {
  extend: "SYNO.SDS.AppInstance",
  appWindowName: "SYNO.SDS.NASDepot.MainWindow",
  constructor: function () {
    this.callParent(arguments);
  }
});

Ext.define("SYNO.SDS.NASDepot.MainWindow", {
  extend: "SYNO.SDS.AppWindow",
  constructor: function (config) {
    this.appInstance = config.appInstance;
    // jsBaseURL is the package's interface folder, webman/3rdparty/<package>.
    var base = (this.jsConfig && this.jsConfig.jsBaseURL) || "webman/3rdparty/SmartNASDepot";
    SYNO.SDS.NASDepot.MainWindow.superclass.constructor.call(this, Ext.apply({
      layout: "fit",
      resizable: true,
      cls: "syno-app-win",
      maximizable: true,
      minimizable: true,
      width: 1020,
      height: 720,
      minWidth: 640,
      minHeight: 480,
      // A new address after every start, so that no page from before is shown.
      html: '<iframe src="' + base + '/index.html?v=' + Date.now() +
        '" style="width:100%;height:100%;border:none;margin:0" title="Smart NAS Depot"></iframe>'
    }, config));
  },
  onClose: function () {
    SYNO.SDS.NASDepot.MainWindow.superclass.onClose.apply(this, arguments);
    this.doClose();
    return true;
  }
});
