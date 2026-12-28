package survarium.gsearch
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.Loader;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import scaleform.clik.layout.LayoutData;
   import survarium.Picture;
   import survarium.constants.GameMode;
   import survarium.data.LocalizationData;
   
   public class LobbyGameLoad extends MovieClip
   {
      
      // The map's picture (pictures/, a Picture), decoded while the loading screen shows it.
      protected var _backImage:Sprite = new Sprite();

      private var _backPicture:Class;

      private var _backShown:Loader;
      
      protected var _frontTopImage:Bitmap = new Bitmap();
      
      protected var _frontBottomImage:Bitmap = new Bitmap();
      
      public var layoutData:LayoutData;
      
      public var label_status:TextField;
      
      public var levelLabel:MovieClip;
      
      public var textDescription:TextField;
      
      public var loading:MovieClip;
      
      protected var _bottomContainer:MovieClip = new MovieClip();
      
      public function LobbyGameLoad()
      {
         super();
         stop();
         this._frontTopImage.bitmapData = new LoadingTop() as BitmapData;
         this._frontBottomImage.bitmapData = new LoadingBottom() as BitmapData;
         addChild(this._bottomContainer);
         this._bottomContainer.addChild(this._frontBottomImage);
         this._bottomContainer.addChild(this.textDescription);
         this._bottomContainer.addChild(this.levelLabel);
         this._bottomContainer.addChild(this.loading);
         this.setMode("",1);
         this._frontTopImage.smoothing = this._frontBottomImage.smoothing = true;
         LocalizationData.addCallback(this.initLocal,"label_status");
         addEventListener(Event.ADDED_TO_STAGE,this.init);
      }
      
      private function init(e:Event) : void
      {
         removeEventListener(Event.ADDED_TO_STAGE,this.init);
         stage.addEventListener(Event.RESIZE,this.placeImages);
      }
      
      protected function initLocal(value:String) : void
      {
         LocalizationData.addTextField(this.label_status,"label_status");
      }
      
      public function set level(value:String) : void
      {
         _last = this;
         this._level = value;
         this.showLevel();
      }
      
      // The lobby mode the room's match plays (RoomsWindow, its `L` row while the room is in its
      // match; 0 none): a free-for-all's twist shows its own icon (SrvGameModeIcons.forTwist).
      private static var _twist:int = 0;

      // The localized mission title while a mission room is loading (mode 200).
      private static var _missionTitle:String = "";

      private static var _last:LobbyGameLoad;

      private var _icon:uint = 0;

      private var _level:String = "";

      public static function set twist(value:int) : void
      {
         if(value == _twist)
         {
            return;
         }
         _twist = value;
         showLast();
      }

      public static function set missionTitle(value:String) : void
      {
         if(value == _missionTitle)
         {
            return;
         }
         _missionTitle = value;
         showLast();
      }

      private static function showLast() : void
      {
         if(_last != null)
         {
            _last.showIcon();
            _last.showLevel();
         }
      }

      public function setMode(value:String, icon:uint = 0) : void
      {
         _last = this;
         this._icon = icon;
         this.levelLabel.textMode.autoSize = TextFieldAutoSize.LEFT;
         this.levelLabel.textMode.text = value;
         this.showIcon();
      }

      private function showIcon() : void
      {
         this.levelLabel.modeIcon.gotoAndStop(SrvGameModeIcons.forTwist(this._icon,_twist) + 1);
         this.sortLevelName();
      }

      private function showLevel() : void
      {
         var shown:String = _twist == GameMode.MISSION && _missionTitle != "" ? _missionTitle : this._level;
         this.levelLabel.textLevel.autoSize = TextFieldAutoSize.LEFT;
         this.levelLabel.textLevel.multiline = false;
         this.levelLabel.textLevel.text = shown;
         this.sortLevelName();
      }
      
      private function sortLevelName() : void
      {
         this.levelLabel.modeIcon.x = this.levelLabel.textMode.x + this.levelLabel.textMode.textWidth + 18;
         this.levelLabel.textLevel.x = this.levelLabel.modeIcon.x + this.levelLabel.modeIcon.width + 16;
         var totalWidth:int = this.levelLabel.textLevel.x + this.levelLabel.textLevel.textWidth;
         this.levelLabel.x = (this._frontBottomImage.width - totalWidth) / 2;
      }
      
      public function set status(value:String) : void
      {
         if(this.label_status)
         {
            this.label_status.text = value;
         }
      }
      
      public function set description(value:String) : void
      {
         this.textDescription.text = value;
      }
      
      public function backgroundImage(value:Class) : void
      {
         this.releaseBackground();
         this._backPicture = value;
         this.showBackground();
         this.placeImages();
         addChildAt(this._bottomContainer,0);
         addChildAt(this._frontTopImage,0);
         addChildAt(this._backImage,0);
      }
      
      // The picture shown again (the loading screen shown after its release).
      public function showBackground() : void
      {
         if(this._backShown == null && this._backPicture != null)
         {
            this._backShown = Picture.shown(this._backPicture);
            this._backImage.addChild(this._backShown);
         }
      }

      // The picture let go (its decoded pixels freed): the loading screen is hidden.
      public function releaseBackground() : void
      {
         if(this._backShown != null)
         {
            this._backImage.removeChild(this._backShown);
            this._backShown.unloadAndStop();
            this._backShown = null;
         }
      }

      public function placeImages(e:Event = null) : void
      {
         var scaleFactorTop:Number = stage.stageWidth / 1920;
         var scaleFactor:Number = Math.max(0,Math.max(scaleFactorTop,stage.stageHeight / 1080));
         trace("setBACKGROUND::",stage.stageWidth,stage.stageHeight,"scale::",scaleFactor);
         this._frontTopImage.scaleX = scaleFactorTop;
         this._frontTopImage.scaleY = scaleFactorTop;
         this._bottomContainer.scaleX = scaleFactorTop;
         this._bottomContainer.scaleY = scaleFactorTop;
         var topOffset:Number = 176 * scaleFactorTop;
         var bottomOffset:Number = 251 * scaleFactorTop;
         var backgroundArea:Number = stage.stageHeight - topOffset - bottomOffset;
         var imageW:int = this._backPicture != null ? int(Object(this._backPicture).WIDTH) : 0;
         var imageH:int = this._backPicture != null ? int(Object(this._backPicture).HEIGHT) : 0;
         if(imageH > 0)
         {
            var backImageScale:Number = Math.max(0,Math.max(scaleFactorTop,backgroundArea / imageH));
            this._backImage.scaleX = backImageScale;
            this._backImage.scaleY = backImageScale;
            this._backImage.y = topOffset + (backgroundArea - imageH * backImageScale) / 2;
            if(topOffset < this._backImage.y || this._backImage.y + imageH * backImageScale < stage.stageHeight - bottomOffset)
            {
               this._backImage.y = topOffset;
            }
            this._backImage.x = stage.stageWidth / 2 - imageW * backImageScale / 2;
         }
         this._frontTopImage.x = 0;
         this._frontTopImage.y = 0;
         this._frontTopImage.x = 0;
         this._frontTopImage.y = 0;
         this._bottomContainer.x = 0;
         this._bottomContainer.y = stage.stageHeight - this._bottomContainer.height;
         this.label_status.visible = false;
         this.levelLabel.y = 281;
         this.sortLevelName();
         this.textDescription.x = (this._frontBottomImage.width - this.textDescription.width) / 2;
         this.textDescription.y = 440;
         this.textDescription.height = 112;
         this.loading.x = (this._frontBottomImage.width - this.loading.width) / 2 + 4;
         this.loading.y = 367;
         this.loading._percent.visible = false;
      }
      
      public function clearPlayers() : void
      {
      }
      
      public function addPlayer(value:Object, team:uint = 0) : void
      {
      }
      
      public function removePlayer(value:String) : void
      {
      }
      
      public function setData(value:Object) : void
      {
      }
      
      public function updateContent() : void
      {
      }
   }
}

