package lobby_menu_fla
{
   import flash.display.*;
   import flash.text.TextField;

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
