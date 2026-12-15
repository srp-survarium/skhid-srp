package
{
   import adobe.utils.*;
   import flash.accessibility.*;
   import flash.desktop.*;
   import flash.display.*;
   import flash.errors.*;
   import flash.events.*;
   import flash.external.*;
   import flash.filters.*;
   import flash.geom.*;
   import flash.globalization.*;
   import flash.media.*;
   import flash.net.*;
   import flash.net.drm.*;
   import flash.printing.*;
   import flash.profiler.*;
   import flash.sampler.*;
   import flash.sensors.*;
   import flash.system.*;
   import flash.text.*;
   import flash.text.engine.*;
   import flash.text.ime.*;
   import flash.ui.*;
   import flash.utils.*;
   import flash.xml.*;
   import survarium.gsearch.LobbyGameSearch;
   
   public dynamic class LobbyGameSearchPrepare extends LobbyGameSearch
   {
      
      public function LobbyGameSearchPrepare()
      {
         super();
         this.__setProp_btnLeave_GameSearchPrepare_Layer1y_0();
      }
      
      internal function __setProp_btnLeave_GameSearchPrepare_Layer1y_0() : *
      {
         try
         {
            btnLeave["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btnLeave.autoRepeat = false;
         btnLeave.autoSize = "none";
         btnLeave.data = "";
         btnLeave.enabled = true;
         btnLeave.enableInitCallback = false;
         btnLeave.focusable = true;
         btnLeave.label = "Play";
         btnLeave.selected = false;
         btnLeave.toggle = false;
         btnLeave.visible = true;
         try
         {
            btnLeave["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}

