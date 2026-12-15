package survarium.gsearch
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.text.TextField;
   import scaleform.clik.layout.LayoutData;
   import survarium.data.LocalizationData;
   
   public class LobbyGameLoad extends MovieClip
   {
      
      protected var _backImage:Bitmap = new Bitmap();
      
      protected var _frontImage:Bitmap = new Bitmap();
      
      protected var _logo:MovieClip;
      
      public var layoutData:LayoutData;
      
      public var label_status:TextField;
      
      public var textLevel:TextField;
      
      public var loading:MovieClip;
      
      public function LobbyGameLoad()
      {
         super();
         stop();
         this._frontImage.bitmapData = new LevelLoadOverlay() as BitmapData;
         this._backImage.smoothing = this._frontImage.smoothing = true;
         LocalizationData.addCallback(this.initLocal,"label_status");
         this._logo = this.loading._logo;
         this._logo.x -= 3;
         this._logo.y -= 3;
         addEventListener(Event.ADDED_TO_STAGE,this.init);
      }
      
      private function init(param1:Event) : void
      {
         removeEventListener(Event.ADDED_TO_STAGE,this.init);
         stage.addEventListener(Event.RESIZE,this.placeImages);
      }
      
      protected function initLocal(param1:String) : void
      {
         LocalizationData.addTextField(this.label_status,"label_status");
      }
      
      public function set level(param1:String) : void
      {
         this.textLevel.text = param1;
      }
      
      public function set status(param1:String) : void
      {
         if(this.label_status)
         {
            this.label_status.text = param1;
         }
      }
      
      public function backgroundImage(param1:Class) : void
      {
         this._backImage.bitmapData = new param1();
         this.placeImages();
         addChildAt(this._frontImage,0);
         addChildAt(this._backImage,0);
      }
      
      public function placeImages(param1:Event = null) : void
      {
         var _loc2_:Number = Math.max(0,Math.max(stage.stageWidth / 1920,stage.stageHeight / 1200));
         trace("setBACKGROUND::",stage.stageWidth,stage.stageHeight,"scale::",_loc2_);
         this._backImage.scaleX = _loc2_;
         this._backImage.scaleY = _loc2_;
         this._frontImage.scaleX = _loc2_;
         this._frontImage.scaleY = _loc2_;
         this._backImage.y = stage.stageHeight / 2 - this._backImage.height / 2;
         this._backImage.x = stage.stageWidth / 2 - this._backImage.width / 2;
         this._frontImage.y = stage.stageHeight / 2 - this._frontImage.height / 2;
         this._frontImage.x = stage.stageWidth / 2 - this._frontImage.width / 2;
         this.loading.y = stage.stageHeight - y - 100;
         this.loading.x = stage.stageWidth / 2 - this.loading.width / 2;
      }
      
      public function clearPlayers() : void
      {
      }
      
      public function addPlayer(param1:Object, param2:uint = 0) : void
      {
      }
      
      public function removePlayer(param1:String) : void
      {
      }
      
      public function setData(param1:Object) : void
      {
      }
      
      public function updateContent() : void
      {
      }
   }
}

