package lobby_menu_fla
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
   
   public dynamic class panel_info_38 extends MovieClip
   {
      
      public var icon:MovieClip;
      
      public var top_rank_icon:MovieClip;
      
      public var hintButton:EqButton;
      
      public var txLevel:TextField;
      
      public var progress_indicator:TopPanelPlayerProgress;
      
      public var textFieldName:FixedTextTopNickname;
      
      public var textFieldFaction:TextField;
      
      public var textFieldLevel:TextField;
      
      public function panel_info_38()
      {
         super();
         addFrameScript(0,this.frame1);
         this.__setProp_progress_indicator_panel_info_();
      }
      
      internal function __setProp_progress_indicator_panel_info_() : *
      {
         try
         {
            this.progress_indicator["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         this.progress_indicator.enabled = true;
         this.progress_indicator.enableInitCallback = false;
         this.progress_indicator.maximum = 100;
         this.progress_indicator.minimum = 0;
         this.progress_indicator.value = 0;
         this.progress_indicator.visible = true;
         try
         {
            this.progress_indicator["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function frame1() : *
      {
         this.hintButton.tooltipRendererName = "SrvProfileTipRenderer";
      }
   }
}

