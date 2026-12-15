package survarium.gsearch
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.external.ExternalInterface;
   import flash.filters.DropShadowFilter;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import survarium.data.LocalizationData;
   
   public class LobbyGameSearch extends MovieClip
   {
      
      public var textPlace:TextField;
      
      public var textTime:TextField;
      
      public var textMTime:TextField;
      
      public var btnLeave:Button;
      
      public var label_quenue:TextField;
      
      public var label_time_current:TextField;
      
      public var label_time_average:TextField;
      
      public var overLayer:Sprite;
      
      protected var label_sync:TextField = new TextField();
      
      protected var label_sync_fr:TextFormat;
      
      public function LobbyGameSearch()
      {
         super();
         stop();
         y += 1;
         if(this.btnLeave)
         {
            this.btnLeave.addEventListener(ButtonEvent.CLICK,this.leaveQuenue);
         }
         this.btnLeave.preventAutosizing = true;
         var _loc1_:TextFormat = this.textPlace.getTextFormat();
         _loc1_.align = TextFormatAlign.CENTER;
         this.textPlace.defaultTextFormat = _loc1_;
         this.textTime.defaultTextFormat = _loc1_;
         this.textMTime.defaultTextFormat = _loc1_;
         this.label_sync.width = this.label_time_current.width;
         this.label_sync.height = 87;
         this.label_sync.multiline = true;
         this.label_sync.wordWrap = true;
         this.label_sync_fr = new TextFormat("Tahoma",16,16777215);
         this.label_sync_fr.align = TextFormatAlign.CENTER;
         this.label_sync.defaultTextFormat = this.label_sync_fr;
         this.label_sync.selectable = false;
         this.label_sync.filters = [new DropShadowFilter(0,0,0,1,9,9,1.5)];
         LocalizationData.addCallback(this.initLocal,"label_quenue");
      }
      
      protected function initLocal(param1:String) : void
      {
         if(this.label_quenue)
         {
            LocalizationData.addTextField(this.label_quenue,"label_quenue");
         }
         if(this.label_time_current)
         {
            LocalizationData.addTextField(this.label_time_current,"label_time_current");
         }
         if(this.label_time_average)
         {
            LocalizationData.addTextField(this.label_time_average,"label_time_average");
         }
         if(this.btnLeave)
         {
            LocalizationData.addButton(this.btnLeave,"btnLeave");
         }
      }
      
      public function set sync_text(param1:String) : void
      {
         trace("sync_text");
         if(!this.contains(this.label_sync) || this.label_sync.text != param1)
         {
            addChild(this.label_sync);
            this.label_sync.x = this.label_time_current.x;
            this.label_sync.y = this.label_time_current.y;
            this.label_quenue.visible = false;
            this.label_time_current.visible = false;
            this.label_time_average.visible = false;
            this.textPlace.visible = false;
            this.textMTime.visible = false;
            this.textTime.visible = false;
            this.btnLeave.visible = false;
            this.btnLeave.enabled = false;
            this.btnLeave.mouseEnabled = false;
         }
         this.label_sync.text = param1;
      }
      
      public function set currentTime(param1:String) : void
      {
         this.textTime.text = param1;
      }
      
      public function set averageTime(param1:String) : void
      {
         this.textMTime.text = param1;
      }
      
      public function reset_sync() : void
      {
         trace("reset_sync");
         if(this.contains(this.label_sync))
         {
            removeChild(this.label_sync);
            this.label_quenue.visible = true;
            this.label_time_current.visible = true;
            this.label_time_average.visible = true;
            this.textPlace.visible = true;
            this.textMTime.visible = true;
            this.textTime.visible = true;
            this.btnLeave.visible = true;
            this.btnLeave.enabled = true;
            this.btnLeave.mouseEnabled = true;
         }
      }
      
      public function setPlace(param1:uint, param2:uint) : void
      {
         this.textPlace.text = param1.toString() + " " + LocalizationData.getName("of") + " " + param2.toString();
      }
      
      protected function leaveQuenue(param1:ButtonEvent) : void
      {
         ExternalInterface.call("leave_queue");
      }
   }
}

